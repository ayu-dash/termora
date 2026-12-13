use crate::config::{AppConfig, ColorConfig, SessionConfig};
use crate::session::TerminalSession;
use crate::shell::quote_posix_shell_paths;
use crate::term_colors::Rgb;
use crate::terminal::TerminalClipboardEvent;
use alacritty_terminal::term::ClipboardType;
use base64::Engine as _;
use glib::ControlFlow;
use gtk4::gdk;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, DragSource, DrawingArea, DropTarget,
    GestureClick, GestureDrag, Orientation,
};
use pango::{AttrColor, AttrInt, AttrList, FontDescription, Underline, Weight};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const CONTENT_PADDING_X: f64 = 12.0;

/// A position in terminal grid/content coordinates (stable across viewport scroll).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellPos {
    /// Absolute grid line (negative = scrollback history above visible top).
    row: i32,
    col: i32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Selection {
    anchor: Option<CellPos>,
    end: Option<CellPos>,
    active: bool,
}

impl Selection {
    fn clear(&mut self) {
        self.anchor = None;
        self.end = None;
        self.active = false;
    }

    fn normalized(&self) -> Option<(CellPos, CellPos)> {
        let a = self.anchor?;
        let b = self.end?;
        if (a.row, a.col) <= (b.row, b.col) {
            Some((a, b))
        } else {
            Some((b, a))
        }
    }

    fn contains_grid(&self, grid_row: i32, col: i32) -> bool {
        let Some((s, e)) = self.normalized() else {
            return false;
        };
        if grid_row < s.row || grid_row > e.row {
            return false;
        }
        if s.row == e.row {
            return col >= s.col && col <= e.col;
        }
        if grid_row == s.row {
            return col >= s.col;
        }
        if grid_row == e.row {
            return col <= e.col;
        }
        true
    }
}

#[derive(Clone, Copy)]
struct CellMetrics {
    char_width: f64,
    line_height: f64,
}

type KittySurfaceCache = Rc<RefCell<std::collections::HashMap<u64, Rc<gtk4::cairo::ImageSurface>>>>;

struct DrawContext<'a> {
    session: &'a Rc<RefCell<TerminalSession>>,
    metrics: &'a Rc<RefCell<CellMetrics>>,
    kitty_cache: &'a KittySurfaceCache,
    selection: &'a Rc<RefCell<Selection>>,
    palette: &'a ColorConfig,
    font_family: &'a str,
    font_size: &'a Rc<Cell<f32>>,
    search_ui: &'a Rc<SearchUi>,
    drawing_area: &'a DrawingArea,
}

struct Pane {
    widget: gtk4::Box,
    drawing_area: DrawingArea,
}

#[derive(Clone)]
struct PaneRuntime {
    drawing_area: DrawingArea,
    alive: Rc<std::cell::Cell<bool>>,
    session: Rc<RefCell<TerminalSession>>,
}

struct SplitState {
    root_holder: gtk4::Box,
    is_split: bool,
    runtimes: Vec<PaneRuntime>,
}

#[derive(Clone)]
struct SearchUi {
    entry: gtk4::SearchEntry,
    container: gtk4::Box,
    last_match: Rc<RefCell<Option<(i32, usize)>>>,
    query: Rc<RefCell<String>>,
    target_area: Rc<RefCell<Option<DrawingArea>>>,
}

fn focused_runtime(split_state: &Rc<RefCell<SplitState>>) -> Option<PaneRuntime> {
    let st = split_state.borrow();
    st.runtimes
        .iter()
        .find(|rt| rt.drawing_area.has_focus())
        .cloned()
        .or_else(|| st.runtimes.first().cloned())
}

fn focus_focused_or_first_pane(split_state: &Rc<RefCell<SplitState>>) {
    if let Some(rt) = focused_runtime(split_state) {
        rt.drawing_area.grab_focus();
    }
}

fn perform_search(
    split_state: &Rc<RefCell<SplitState>>,
    search_ui: &Rc<SearchUi>,
    query: &str,
    forward: bool,
) {
    let query = query.trim();
    *search_ui.query.borrow_mut() = query.to_string();
    if query.is_empty() {
        *search_ui.last_match.borrow_mut() = None;
        *search_ui.target_area.borrow_mut() = None;
        return;
    }
    let Some(rt) = focused_runtime(split_state) else {
        *search_ui.target_area.borrow_mut() = None;
        return;
    };
    let Ok(mut sess) = rt.session.try_borrow_mut() else {
        return;
    };
    let (_cols, rows) = sess.engine.size();
    let history = sess.engine.history_size() as i32;
    let bottom = rows as i32 - 1;
    let display_offset = sess.engine.display_offset() as i32;
    let top_visible = -display_offset;
    let mut start = search_ui
        .last_match
        .borrow()
        .map(|(l, _)| l)
        .unwrap_or(if forward {
            top_visible
        } else {
            bottom - display_offset
        });
    start += if forward { 1 } else { -1 };
    start = start.clamp(-history, bottom);

    if let Some((line, col)) = sess.engine.search(query, start, forward) {
        *search_ui.last_match.borrow_mut() = Some((line, col));
        *search_ui.target_area.borrow_mut() = Some(rt.drawing_area.clone());
        // Scroll to show match with context.
        let rows_i = rows as i32;
        let target_top = line - (rows_i / 4).max(0);
        let mut new_offset = -target_top;
        new_offset = new_offset.clamp(0, history);
        let cur = display_offset;
        if new_offset > cur {
            sess.engine.scroll_display_up((new_offset - cur) as usize);
        } else if new_offset < cur {
            sess.engine.scroll_display_down((cur - new_offset) as usize);
        }
        drop(sess);
        rt.drawing_area.queue_draw();
    } else {
        *search_ui.last_match.borrow_mut() = None;
        *search_ui.target_area.borrow_mut() = None;
    }
}

fn collect_descendant_drawing_areas(widget: &gtk4::Widget, out: &mut Vec<DrawingArea>) {
    if let Ok(da) = widget.clone().downcast::<DrawingArea>() {
        out.push(da);
        return;
    }
    if let Ok(paned) = widget.clone().downcast::<gtk4::Paned>() {
        if let Some(c) = paned.start_child() {
            collect_descendant_drawing_areas(&c, out);
        }
        if let Some(c) = paned.end_child() {
            collect_descendant_drawing_areas(&c, out);
        }
    } else if let Ok(b) = widget.clone().downcast::<gtk4::Box>() {
        let mut child = b.first_child();
        while let Some(c) = child {
            collect_descendant_drawing_areas(&c, out);
            child = c.next_sibling();
        }
    }
}

fn find_descendant_drawing_area(widget: &gtk4::Widget, prefer_end: bool) -> Option<DrawingArea> {
    if let Ok(da) = widget.clone().downcast::<DrawingArea>() {
        return Some(da);
    }
    if let Ok(paned) = widget.clone().downcast::<gtk4::Paned>() {
        let (first, second) = if prefer_end {
            (paned.end_child(), paned.start_child())
        } else {
            (paned.start_child(), paned.end_child())
        };
        if let Some(c) = first {
            if let Some(da) = find_descendant_drawing_area(&c, prefer_end) {
                return Some(da);
            }
        }
        if let Some(c) = second {
            if let Some(da) = find_descendant_drawing_area(&c, prefer_end) {
                return Some(da);
            }
        }
    } else if let Ok(b) = widget.clone().downcast::<gtk4::Box>() {
        let mut child = b.first_child();
        while let Some(c) = child {
            if let Some(da) = find_descendant_drawing_area(&c, prefer_end) {
                return Some(da);
            }
            child = c.next_sibling();
        }
    }
    None
}

fn focus_pane_in_direction(_state: &SplitState, current: &DrawingArea, dir: &str) {
    // Walk up the split tree to find an ancestor split oriented in the requested direction.
    let Some(mut child) = current.parent().map(|w| w.upcast::<gtk4::Widget>()) else {
        return;
    };
    while let Some(parent) = child.parent() {
        if let Ok(paned) = parent.clone().downcast::<gtk4::Paned>() {
            let orient = paned.orientation();
            let is_start = paned.start_child().is_some_and(|c| c == child);
            let is_end = paned.end_child().is_some_and(|c| c == child);
            let target_child = match orient {
                Orientation::Horizontal => match dir {
                    "left" if is_end => paned.start_child(),
                    "right" if is_start => paned.end_child(),
                    _ => None,
                },
                Orientation::Vertical => match dir {
                    "up" if is_end => paned.start_child(),
                    "down" if is_start => paned.end_child(),
                    _ => None,
                },
                _ => None,
            };
            if let Some(target) = target_child {
                // Prefer the pane closest to the boundary crossed.
                let prefer_end = matches!(dir, "left" | "up");
                if let Some(da) = find_descendant_drawing_area(&target, prefer_end) {
                    da.grab_focus();
                }
                return;
            }
            child = paned.upcast::<gtk4::Widget>();
            continue;
        }
        // Reached a non-paned container (e.g. root holder) without finding a match.
        return;
    }
}

fn create_pane(
    app_cfg: &AppConfig,
    palette_rc: &Rc<ColorConfig>,
    split_state: &Rc<RefCell<SplitState>>,
    title_label: &Rc<gtk4::Label>,
    search_ui: &Rc<SearchUi>,
) -> Option<Pane> {
    let session_cfg = SessionConfig::from_app_config(app_cfg);
    let font_family = app_cfg.font.family.clone();
    let base_font_size = app_cfg.font.size.max(1.0);
    let font_size = Rc::new(Cell::new(base_font_size));

    let session = match TerminalSession::spawn(session_cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to spawn terminal session: {e:#}");
            return None;
        }
    };

    let drawing_area = DrawingArea::new();
    drawing_area.set_hexpand(true);
    drawing_area.set_vexpand(true);
    drawing_area.set_focusable(true);
    drawing_area.add_css_class("termora-surface");

    let metrics = Rc::new(RefCell::new(CellMetrics {
        char_width: 9.0,
        line_height: 18.0,
    }));
    let session_rc = Rc::new(RefCell::new(session));
    let selection_rc = Rc::new(RefCell::new(Selection::default()));
    let kitty_cache: KittySurfaceCache = Rc::new(RefCell::new(std::collections::HashMap::new()));

    let metrics_draw = metrics.clone();
    let kitty_cache_draw = kitty_cache.clone();
    let session_draw = session_rc.clone();
    let selection_draw = selection_rc.clone();
    let palette_draw = palette_rc.clone();
    let font_family_draw = font_family.clone();
    let search_draw = search_ui.clone();
    let drawing_draw_area = drawing_area.clone();
    let font_size_draw = font_size.clone();
    drawing_area.set_draw_func(move |_area, cr, width, height| {
        let ctx = DrawContext {
            session: &session_draw,
            metrics: &metrics_draw,
            kitty_cache: &kitty_cache_draw,
            selection: &selection_draw,
            palette: &palette_draw,
            font_family: &font_family_draw,
            font_size: &font_size_draw,
            search_ui: &search_draw,
            drawing_area: &drawing_draw_area,
        };
        draw_terminal(cr, width, height, &ctx);
    });

    // Keyboard input -> PTY (and copy/split shortcuts).
    let key_controller = gtk4::EventControllerKey::new();
    let session_key = session_rc.clone();
    let selection_key = selection_rc.clone();
    let drawing_key = drawing_area.clone();
    let split_for_key = split_state.clone();
    let app_cfg_for_key = app_cfg.clone();
    let palette_for_key = palette_rc.clone();
    let title_for_key = title_label.clone();
    let search_for_key = search_ui.clone();
    let font_size_key = font_size.clone();
    let base_font_size_key = base_font_size;
    key_controller.connect_key_pressed(move |_ctrl, keyval, _keycode, modifier| {
        let ctrl = modifier.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = modifier.contains(gdk::ModifierType::SHIFT_MASK);

        // Zoom controls (font size): Ctrl + '+'/'=' , Ctrl + '-' , Ctrl + '0' (reset)
        if ctrl {
            let mut zoom_delta: f32 = 0.0;
            let mut zoom_reset = false;
            match keyval {
                gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => zoom_delta = 1.0,
                gdk::Key::minus | gdk::Key::underscore | gdk::Key::KP_Subtract => zoom_delta = -1.0,
                gdk::Key::_0 | gdk::Key::KP_0 => zoom_reset = true,
                _ => {}
            }
            if zoom_delta != 0.0 || zoom_reset {
                let new_size = if zoom_reset {
                    base_font_size_key
                } else {
                    (font_size_key.get() + zoom_delta).clamp(6.0, 72.0)
                };
                font_size_key.set(new_size);
                drawing_key.queue_draw();
                return glib::Propagation::Stop;
            }
        }

        if ctrl && shift {
            // Focus navigation: arrows and vim keys (h/j/k/l).
            let dir = match keyval {
                gdk::Key::Left => Some("left"),
                gdk::Key::Right => Some("right"),
                gdk::Key::Up => Some("up"),
                gdk::Key::Down => Some("down"),
                _ => keyval.to_unicode().and_then(|ch| match ch {
                    'h' | 'H' => Some("left"),
                    'j' | 'J' => Some("down"),
                    'k' | 'K' => Some("up"),
                    'l' | 'L' => Some("right"),
                    _ => None,
                }),
            };
            if let Some(dir) = dir {
                if let Ok(st) = split_for_key.try_borrow() {
                    focus_pane_in_direction(&st, &drawing_key, dir);
                }
                return glib::Propagation::Stop;
            }

            if let Some(ch) = keyval.to_unicode() {
                // Ctrl+Shift+W: close focused split pane (collapse its parent split).
                if ch == 'W' || ch == 'w' {
                    if let Some(leaf) = drawing_key
                        .parent()
                        .and_then(|w| w.downcast::<gtk4::Box>().ok())
                    {
                        if let Some(parent) = leaf.parent() {
                            if let Ok(paned) = parent.clone().downcast::<gtk4::Paned>() {
                                let is_start = paned
                                    .start_child()
                                    .is_some_and(|c| c == leaf.clone().upcast::<gtk4::Widget>());
                                let is_end = paned
                                    .end_child()
                                    .is_some_and(|c| c == leaf.clone().upcast::<gtk4::Widget>());
                                let sibling = if is_start {
                                    paned.end_child()
                                } else if is_end {
                                    paned.start_child()
                                } else {
                                    None
                                };
                                if let Some(sibling) = sibling {
                                    paned.set_start_child(None::<&gtk4::Widget>);
                                    paned.set_end_child(None::<&gtk4::Widget>);
                                    // Stop and terminate sessions in the closed subtree.
                                    if let Ok(mut st) = split_for_key.try_borrow_mut() {
                                        let mut closed_das: Vec<DrawingArea> = Vec::new();
                                        collect_descendant_drawing_areas(
                                            &leaf.clone().upcast(),
                                            &mut closed_das,
                                        );
                                        st.runtimes.retain(|rt| {
                                            if closed_das.iter().any(|d| d == &rt.drawing_area) {
                                                rt.alive.set(false);
                                                if let Ok(mut sess) = rt.session.try_borrow_mut() {
                                                    sess.terminate();
                                                }
                                                false
                                            } else {
                                                true
                                            }
                                        });
                                    }
                                    if let Some(grandparent) = paned.parent() {
                                        if let Ok(gp_paned) =
                                            grandparent.clone().downcast::<gtk4::Paned>()
                                        {
                                            let gp_start =
                                                gp_paned.start_child().is_some_and(|c| {
                                                    c == paned.clone().upcast::<gtk4::Widget>()
                                                });
                                            let gp_end = gp_paned.end_child().is_some_and(|c| {
                                                c == paned.clone().upcast::<gtk4::Widget>()
                                            });
                                            if gp_start {
                                                gp_paned.set_start_child(None::<&gtk4::Widget>);
                                                gp_paned.set_start_child(Some(&sibling));
                                            } else if gp_end {
                                                gp_paned.set_end_child(None::<&gtk4::Widget>);
                                                gp_paned.set_end_child(Some(&sibling));
                                            }
                                        } else if let Ok(root) = grandparent.downcast::<gtk4::Box>()
                                        {
                                            root.remove(&paned);
                                            root.append(&sibling);
                                            if let Ok(mut st) = split_for_key.try_borrow_mut() {
                                                st.is_split = false;
                                            }
                                        }
                                    }
                                    if let Some(da) = find_descendant_drawing_area(&sibling, false)
                                    {
                                        da.grab_focus();
                                    }
                                }
                            } else {
                                // Leaf is directly in root (no split): nothing to close.
                            }
                        }
                    }
                    // Update split flag: if root has a single non-paned child, not split.
                    if let Ok(mut st) = split_for_key.try_borrow_mut() {
                        if let Some(child) = st.root_holder.first_child() {
                            st.is_split = child.downcast::<gtk4::Paned>().is_ok();
                        } else {
                            st.is_split = false;
                        }
                    }
                    return glib::Propagation::Stop;
                }
                // Ctrl+Shift+R: toggle orientation of the immediate split containing focused pane.
                if ch == 'R' || ch == 'r' {
                    if let Some(leaf) = drawing_key
                        .parent()
                        .and_then(|w| w.downcast::<gtk4::Box>().ok())
                    {
                        if let Some(parent) = leaf.parent() {
                            if let Ok(paned) = parent.downcast::<gtk4::Paned>() {
                                let new_orient = match paned.orientation() {
                                    Orientation::Horizontal => Orientation::Vertical,
                                    _ => Orientation::Horizontal,
                                };
                                paned.set_orientation(new_orient);
                            }
                        }
                    }
                    drawing_key.grab_focus();
                    return glib::Propagation::Stop;
                }
                // Ctrl+Shift+S: swap pane positions in the immediate split containing focused pane.
                if ch == 'S' || ch == 's' {
                    if let Some(leaf) = drawing_key
                        .parent()
                        .and_then(|w| w.downcast::<gtk4::Box>().ok())
                    {
                        if let Some(parent) = leaf.parent() {
                            if let Ok(paned) = parent.downcast::<gtk4::Paned>() {
                                let start = paned.start_child();
                                let end = paned.end_child();
                                if let (Some(s), Some(e)) = (start, end) {
                                    paned.set_start_child(None::<&gtk4::Widget>);
                                    paned.set_end_child(None::<&gtk4::Widget>);
                                    paned.set_start_child(Some(&e));
                                    paned.set_end_child(Some(&s));
                                }
                            }
                        }
                    }
                    drawing_key.grab_focus();
                    return glib::Propagation::Stop;
                }
                // Ctrl+Shift+D: split focused pane vertically (side-by-side).
                if ch == 'D' || ch == 'd' {
                    if let Some(new_pane) = create_pane(
                        &app_cfg_for_key,
                        &palette_for_key,
                        &split_for_key,
                        &title_for_key,
                        &search_for_key,
                    ) {
                        let focus_da = new_pane.drawing_area.clone();
                        if let Some(leaf) = drawing_key
                            .parent()
                            .and_then(|w| w.downcast::<gtk4::Box>().ok())
                        {
                            if let Some(parent) = leaf.parent() {
                                let paned = gtk4::Paned::new(Orientation::Horizontal);
                                paned.set_hexpand(true);
                                paned.set_vexpand(true);
                                paned.set_wide_handle(true);
                                if let Ok(parent_paned) = parent.clone().downcast::<gtk4::Paned>() {
                                    let is_start = parent_paned.start_child().is_some_and(|c| {
                                        c == leaf.clone().upcast::<gtk4::Widget>()
                                    });
                                    let is_end = parent_paned.end_child().is_some_and(|c| {
                                        c == leaf.clone().upcast::<gtk4::Widget>()
                                    });
                                    if is_start {
                                        parent_paned.set_start_child(None::<&gtk4::Widget>);
                                        paned.set_start_child(Some(&leaf));
                                        paned.set_end_child(Some(&new_pane.widget));
                                        parent_paned.set_start_child(Some(&paned));
                                    } else if is_end {
                                        parent_paned.set_end_child(None::<&gtk4::Widget>);
                                        paned.set_start_child(Some(&leaf));
                                        paned.set_end_child(Some(&new_pane.widget));
                                        parent_paned.set_end_child(Some(&paned));
                                    }
                                } else if let Ok(root) = parent.downcast::<gtk4::Box>() {
                                    root.remove(&leaf);
                                    paned.set_start_child(Some(&leaf));
                                    paned.set_end_child(Some(&new_pane.widget));
                                    root.append(&paned);
                                }
                                if let Ok(mut st) = split_for_key.try_borrow_mut() {
                                    st.is_split = true;
                                }
                            }
                        }
                        focus_da.grab_focus();
                    }
                    return glib::Propagation::Stop;
                }
                // Ctrl+Shift+E: split focused pane horizontally (top/bottom).
                if ch == 'E' || ch == 'e' {
                    if let Some(new_pane) = create_pane(
                        &app_cfg_for_key,
                        &palette_for_key,
                        &split_for_key,
                        &title_for_key,
                        &search_for_key,
                    ) {
                        let focus_da = new_pane.drawing_area.clone();
                        if let Some(leaf) = drawing_key
                            .parent()
                            .and_then(|w| w.downcast::<gtk4::Box>().ok())
                        {
                            if let Some(parent) = leaf.parent() {
                                let paned = gtk4::Paned::new(Orientation::Vertical);
                                paned.set_hexpand(true);
                                paned.set_vexpand(true);
                                paned.set_wide_handle(true);
                                if let Ok(parent_paned) = parent.clone().downcast::<gtk4::Paned>() {
                                    let is_start = parent_paned.start_child().is_some_and(|c| {
                                        c == leaf.clone().upcast::<gtk4::Widget>()
                                    });
                                    let is_end = parent_paned.end_child().is_some_and(|c| {
                                        c == leaf.clone().upcast::<gtk4::Widget>()
                                    });
                                    if is_start {
                                        parent_paned.set_start_child(None::<&gtk4::Widget>);
                                        paned.set_start_child(Some(&leaf));
                                        paned.set_end_child(Some(&new_pane.widget));
                                        parent_paned.set_start_child(Some(&paned));
                                    } else if is_end {
                                        parent_paned.set_end_child(None::<&gtk4::Widget>);
                                        paned.set_start_child(Some(&leaf));
                                        paned.set_end_child(Some(&new_pane.widget));
                                        parent_paned.set_end_child(Some(&paned));
                                    }
                                } else if let Ok(root) = parent.downcast::<gtk4::Box>() {
                                    root.remove(&leaf);
                                    paned.set_start_child(Some(&leaf));
                                    paned.set_end_child(Some(&new_pane.widget));
                                    root.append(&paned);
                                }
                                if let Ok(mut st) = split_for_key.try_borrow_mut() {
                                    st.is_split = true;
                                }
                            }
                        }
                        focus_da.grab_focus();
                    }
                    return glib::Propagation::Stop;
                }
                // Ctrl+Shift+F: toggle/focus buffer search for focused pane.
                if ch == 'F' || ch == 'f' {
                    search_for_key.container.set_visible(true);
                    search_for_key.entry.grab_focus();
                    search_for_key.entry.select_region(0, -1);
                    return glib::Propagation::Stop;
                }

                // Ctrl+Shift+C: copy selection if present (clipboard + primary selection, best-effort).
                if ch == 'C' || ch == 'c' {
                    let text = {
                        let sel = selection_key.borrow();
                        let s = session_key.borrow();
                        selected_text(&s, &sel)
                    };
                    if let Some(text) = text {
                        if let Some(display) = gdk::Display::default() {
                            display.clipboard().set_text(&text);
                            display.primary_clipboard().set_text(&text);
                        }
                        return glib::Propagation::Stop;
                    }
                }
                // Ctrl+Shift+V: paste clipboard text (or image path, best-effort) into PTY.
                if ch == 'V' || ch == 'v' {
                    if let Some(display) = gdk::Display::default() {
                        let session_paste = session_key.clone();
                        let clipboard = display.clipboard();
                        clipboard.read_text_async(None::<&gtk4::gio::Cancellable>, move |res| {
                            match res {
                                Ok(Some(text)) if !text.is_empty() => {
                                    if let Ok(mut s) = session_paste.try_borrow_mut() {
                                        let bracketed = s.engine.bracketed_paste_enabled();
                                        if bracketed {
                                            let mut data = Vec::with_capacity(text.len() + 12);
                                            data.extend_from_slice(b"\x1b[200~");
                                            data.extend_from_slice(text.as_bytes());
                                            data.extend_from_slice(b"\x1b[201~");
                                            let _ = s.write(&data);
                                        } else {
                                            let _ = s.write(text.as_bytes());
                                        }
                                    }
                                }
                                _ => {
                                    // Best-effort image paste: save clipboard texture to temp file and insert quoted path.
                                    if let Some(display2) = gdk::Display::default() {
                                        let session_paste_img = session_paste.clone();
                                        display2.clipboard().read_texture_async(
                                            None::<&gtk4::gio::Cancellable>,
                                            move |res_tex| {
                                                if let Ok(Some(tex)) = res_tex {
                                                    let ts = std::time::SystemTime::now()
                                                        .duration_since(std::time::UNIX_EPOCH)
                                                        .map(|d| d.as_millis())
                                                        .unwrap_or(0);
                                                    let path = std::path::PathBuf::from(format!(
                                                        "/tmp/opencode/termora-paste-{ts}.png"
                                                    ));
                                                    if tex.save_to_png(&path).is_ok() {
                                                        // Insert raw path for app/TUI paste targets (shell quoting can break path parsing).
                                                        let bytes =
                                                            path.to_string_lossy().into_owned();
                                                        if let Ok(mut s) =
                                                            session_paste_img.try_borrow_mut()
                                                        {
                                                            let bracketed =
                                                                s.engine.bracketed_paste_enabled();
                                                            if bracketed {
                                                                let mut data = Vec::with_capacity(
                                                                    bytes.len() + 12,
                                                                );
                                                                data.extend_from_slice(
                                                                    b"\x1b[200~",
                                                                );
                                                                data.extend_from_slice(
                                                                    bytes.as_bytes(),
                                                                );
                                                                data.extend_from_slice(
                                                                    b"\x1b[201~",
                                                                );
                                                                let _ = s.write(&data);
                                                            } else {
                                                                let _ = s.write(bytes.as_bytes());
                                                            }
                                                        }
                                                    }
                                                }
                                            },
                                        );
                                    }
                                }
                            }
                        });
                    }
                    return glib::Propagation::Stop;
                }
            }
        }

        let (app_cursor, app_keypad) = session_key
            .try_borrow()
            .map(|s| (s.engine.application_cursor(), s.engine.application_keypad()))
            .unwrap_or((false, false));
        let bytes = keyval_to_bytes(keyval, modifier, app_cursor, app_keypad);
        if bytes.is_empty() {
            return glib::Propagation::Proceed;
        }
        if let Ok(mut s) = session_key.try_borrow_mut() {
            let _ = s.write(&bytes);
        }
        // Clear selection on user input.
        if let Ok(mut sel) = selection_key.try_borrow_mut() {
            sel.clear();
            drawing_key.queue_draw();
        }
        glib::Propagation::Stop
    });
    drawing_area.add_controller(key_controller);

    // Mouse selection (left button drag) + auto-scroll when dragging past edges.
    let drag_gesture = GestureDrag::new();
    drag_gesture.set_button(gdk::BUTTON_PRIMARY);
    let drag_last_pos: Rc<RefCell<Option<(f64, f64)>>> = Rc::new(RefCell::new(None));
    let drag_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let mouse_report_drag: Rc<std::cell::Cell<bool>> = Rc::new(std::cell::Cell::new(false));

    let selection_drag_begin = selection_rc.clone();
    let metrics_drag_begin = metrics.clone();
    let session_drag_begin = session_rc.clone();
    let drawing_drag_begin = drawing_area.clone();
    let drag_last_begin = drag_last_pos.clone();
    let drag_timer_begin = drag_timer.clone();
    let mouse_report_drag_begin = mouse_report_drag.clone();
    drag_gesture.connect_drag_begin(move |_gesture, x, y| {
        mouse_report_drag_begin.set(false);
        let shift = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state().contains(gdk::ModifierType::SHIFT_MASK))
            .unwrap_or(false);
        let (mouse_reporting, sgr) = session_drag_begin
            .try_borrow()
            .map(|s| {
                (
                    s.engine.mouse_reporting_enabled(),
                    s.engine.sgr_mouse_enabled(),
                )
            })
            .unwrap_or((false, false));
        if mouse_reporting && !shift {
            mouse_report_drag_begin.set(true);
            let pos = point_to_cell(x, y, &metrics_drag_begin, &session_drag_begin);
            if let (Some(p), Ok(mut s)) = (pos, session_drag_begin.try_borrow_mut()) {
                let col = (p.col as u16).saturating_add(1).max(1);
                let row_vp = p.row + s.engine.display_offset() as i32;
                let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
                let modifier = gdk::Display::default()
                    .and_then(|d| d.default_seat())
                    .and_then(|s| s.keyboard())
                    .map(|k| k.modifier_state())
                    .unwrap_or(gdk::ModifierType::empty());
                let mut buf = Vec::new();
                encode_mouse_event(&mut buf, 0, col, row, true, sgr, false, modifier);
                let _ = s.write(&buf);
            }
            drawing_drag_begin.grab_focus();
            return;
        }
        let pos = point_to_cell(x, y, &metrics_drag_begin, &session_drag_begin);
        let mut started_selection = false;
        if let Ok(mut sel) = selection_drag_begin.try_borrow_mut() {
            let inside_existing = pos
                .zip(sel.normalized())
                .is_some_and(|(p, _)| sel.contains_grid(p.row, p.col));
            if inside_existing {
                sel.active = false;
            } else {
                sel.anchor = pos;
                sel.end = pos;
                sel.active = true;
                started_selection = true;
            }
        }
        if let Ok(mut lp) = drag_last_begin.try_borrow_mut() {
            *lp = Some((x, y));
        }
        if started_selection {
            if let Ok(mut t) = drag_timer_begin.try_borrow_mut() {
                if t.is_none() {
                    let selection_t = selection_drag_begin.clone();
                    let metrics_t = metrics_drag_begin.clone();
                    let session_t = session_drag_begin.clone();
                    let drawing_t = drawing_drag_begin.clone();
                    let drag_last_t = drag_last_begin.clone();
                    let drag_timer_t = drag_timer_begin.clone();
                    let id = glib::timeout_add_local(Duration::from_millis(30), move || {
                        let active = selection_t.try_borrow().map(|s| s.active).unwrap_or(false);
                        if !active {
                            if let Ok(mut t) = drag_timer_t.try_borrow_mut() {
                                *t = None;
                            }
                            return ControlFlow::Break;
                        }
                        let (x, y) = match drag_last_t.try_borrow() {
                            Ok(lp) => match *lp {
                                Some(p) => p,
                                None => return ControlFlow::Continue,
                            },
                            Err(_) => return ControlFlow::Continue,
                        };
                        let h = drawing_t.height() as f64;
                        let step = if y < 0.0 {
                            ((-y) / 18.0).ceil().clamp(1.0, 12.0) as usize
                        } else if y > h {
                            ((y - h) / 18.0).ceil().clamp(1.0, 12.0) as usize
                        } else {
                            0
                        };
                        if step > 0 {
                            if let Ok(mut sess) = session_t.try_borrow_mut() {
                                if y < 0.0 {
                                    sess.engine.scroll_display_up(step);
                                } else {
                                    sess.engine.scroll_display_down(step);
                                }
                            }
                            let edge_y = if y < 0.0 { 0.0 } else { (h - 1.0).max(0.0) };
                            let pos = point_to_cell(x, edge_y, &metrics_t, &session_t);
                            if let Ok(mut sel) = selection_t.try_borrow_mut() {
                                if sel.active {
                                    sel.end = pos;
                                }
                            }
                            drawing_t.queue_draw();
                        }
                        ControlFlow::Continue
                    });
                    *t = Some(id);
                }
            }
        }
        drawing_drag_begin.grab_focus();
        drawing_drag_begin.queue_draw();
    });

    let selection_drag_update = selection_rc.clone();
    let metrics_drag_update = metrics.clone();
    let session_drag_update = session_rc.clone();
    let drawing_drag_update = drawing_area.clone();
    let drag_last_update = drag_last_pos.clone();
    let mouse_report_drag_update = mouse_report_drag.clone();
    drag_gesture.connect_drag_update(move |gesture, off_x, off_y| {
        if let Some((sx, sy)) = gesture.start_point() {
            let x = sx + off_x;
            let y = sy + off_y;
            if mouse_report_drag_update.get() {
                let (sgr, motion_enabled) = session_drag_update
                    .try_borrow()
                    .map(|s| {
                        (
                            s.engine.sgr_mouse_enabled(),
                            s.engine.mouse_motion_enabled(),
                        )
                    })
                    .unwrap_or((false, false));
                if motion_enabled {
                    let pos = point_to_cell(x, y, &metrics_drag_update, &session_drag_update);
                    if let (Some(p), Ok(mut s)) = (pos, session_drag_update.try_borrow_mut()) {
                        let col = (p.col as u16).saturating_add(1).max(1);
                        let row_vp = p.row + s.engine.display_offset() as i32;
                        let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
                        let modifier = gdk::Display::default()
                            .and_then(|d| d.default_seat())
                            .and_then(|s| s.keyboard())
                            .map(|k| k.modifier_state())
                            .unwrap_or(gdk::ModifierType::empty());
                        let mut buf = Vec::new();
                        encode_mouse_event(&mut buf, 0, col, row, true, sgr, true, modifier);
                        let _ = s.write(&buf);
                    }
                }
                drawing_drag_update.queue_draw();
                return;
            }
            if let Ok(mut lp) = drag_last_update.try_borrow_mut() {
                *lp = Some((x, y));
            }
            let pos = point_to_cell(x, y, &metrics_drag_update, &session_drag_update);
            if let Ok(mut sel) = selection_drag_update.try_borrow_mut() {
                if sel.active {
                    sel.end = pos;
                }
            }
            let h = drawing_drag_update.height() as f64;
            if y < 0.0 || y > h {
                if let Ok(mut sess) = session_drag_update.try_borrow_mut() {
                    if y < 0.0 {
                        sess.engine.scroll_display_up(1);
                    } else {
                        sess.engine.scroll_display_down(1);
                    }
                }
                let edge_y = if y < 0.0 { 0.0 } else { (h - 1.0).max(0.0) };
                let pos = point_to_cell(x, edge_y, &metrics_drag_update, &session_drag_update);
                if let Ok(mut sel) = selection_drag_update.try_borrow_mut() {
                    if sel.active {
                        sel.end = pos;
                    }
                }
            }
            drawing_drag_update.queue_draw();
        }
    });

    let selection_drag_end = selection_rc.clone();
    let drawing_drag_end = drawing_area.clone();
    let drag_last_end = drag_last_pos.clone();
    let drag_timer_end = drag_timer.clone();
    let mouse_report_drag_end = mouse_report_drag.clone();
    let session_drag_end = session_rc.clone();
    let metrics_drag_end = metrics.clone();
    drag_gesture.connect_drag_end(move |gesture, off_x, off_y| {
        if mouse_report_drag_end.get() {
            mouse_report_drag_end.set(false);
            let sgr = session_drag_end
                .try_borrow()
                .map(|s| s.engine.sgr_mouse_enabled())
                .unwrap_or(false);
            if let Some((sx, sy)) = gesture.start_point() {
                let x = sx + off_x;
                let y = sy + off_y;
                let pos = point_to_cell(x, y, &metrics_drag_end, &session_drag_end);
                if let (Some(p), Ok(mut s)) = (pos, session_drag_end.try_borrow_mut()) {
                    let col = (p.col as u16).saturating_add(1).max(1);
                    let row_vp = p.row + s.engine.display_offset() as i32;
                    let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
                    let modifier = gdk::Display::default()
                        .and_then(|d| d.default_seat())
                        .and_then(|s| s.keyboard())
                        .map(|k| k.modifier_state())
                        .unwrap_or(gdk::ModifierType::empty());
                    let mut buf = Vec::new();
                    encode_mouse_event(&mut buf, 0, col, row, false, sgr, false, modifier);
                    let _ = s.write(&buf);
                }
            }
            drawing_drag_end.queue_draw();
            return;
        }

        let click_without_drag = off_x.abs() < 2.0 && off_y.abs() < 2.0;
        let ctrl = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state().contains(gdk::ModifierType::CONTROL_MASK))
            .unwrap_or(false);
        if click_without_drag && ctrl {
            if let Some((sx, sy)) = gesture.start_point() {
                let x = sx + off_x;
                let y = sy + off_y;
                if let Ok(sess) = session_drag_end.try_borrow() {
                    if let Some(target) = detect_link_target_at(&sess, x, y, &metrics_drag_end) {
                        open_uri_or_path(&target, session_cwd(&sess).as_deref());
                    }
                }
            }
        }

        if let Ok(mut sel) = selection_drag_end.try_borrow_mut() {
            let was_active = sel.active;
            sel.active = false;
            let clear = click_without_drag || (was_active && sel.anchor == sel.end);
            if !clear && sel.normalized().is_some() {
                // Set primary selection on finalized selection (best-effort, X11/Wayland where supported).
                if let (Ok(sess), Some(display)) =
                    (session_drag_end.try_borrow(), gdk::Display::default())
                {
                    if let Some(text) = selected_text(&sess, &sel) {
                        display.primary_clipboard().set_text(&text);
                    }
                }
            }
            if clear {
                sel.clear();
            }
        }
        if let Ok(mut lp) = drag_last_end.try_borrow_mut() {
            *lp = None;
        }
        if let Ok(mut t) = drag_timer_end.try_borrow_mut() {
            if let Some(id) = t.take() {
                id.remove();
            }
        }
        drawing_drag_end.queue_draw();
    });
    drawing_area.add_controller(drag_gesture);

    // Track pointer position for accurate mouse reporting and hyperlink hover feedback.
    let last_pointer: Rc<Cell<Option<(f64, f64)>>> = Rc::new(Cell::new(None));
    let motion_controller = gtk4::EventControllerMotion::new();
    let last_pointer_motion = last_pointer.clone();
    let session_motion = session_rc.clone();
    let metrics_motion = metrics.clone();
    let drawing_motion = drawing_area.clone();
    motion_controller.connect_motion(move |_ctrl, x, y| {
        last_pointer_motion.set(Some((x, y)));
        // Hover cursor/tooltip for links (best-effort).
        if let Ok(sess) = session_motion.try_borrow() {
            if let Some(target) = detect_link_target_at(&sess, x, y, &metrics_motion) {
                drawing_motion.set_cursor_from_name(Some("pointer"));
                let tip = if target.len() > 120 {
                    format!("{}…", &target[..120])
                } else {
                    target
                };
                drawing_motion.set_tooltip_text(Some(&tip));
                return;
            }
        }
        drawing_motion.set_cursor(None);
        drawing_motion.set_tooltip_text(None);
    });
    let last_pointer_leave = last_pointer.clone();
    let drawing_leave = drawing_area.clone();
    motion_controller.connect_leave(move |_ctrl| {
        last_pointer_leave.set(None);
        drawing_leave.set_cursor(None);
        drawing_leave.set_tooltip_text(None);
    });
    drawing_area.add_controller(motion_controller);

    // Mouse wheel / touchpad: Ctrl+wheel zoom, otherwise scrollback or mouse reporting.
    let scroll_controller =
        gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    let session_scroll = session_rc.clone();
    let drawing_scroll = drawing_area.clone();
    let metrics_scroll = metrics.clone();
    let last_pointer_scroll = last_pointer.clone();
    let font_size_scroll = font_size.clone();
    let base_font_size_scroll = base_font_size;
    scroll_controller.connect_scroll(move |_ctrl, dx, dy| {
        if dy == 0.0 && dx == 0.0 {
            return glib::Propagation::Proceed;
        }
        let mods = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state())
            .unwrap_or(gdk::ModifierType::empty());
        let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
        let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);

        // Ctrl+wheel zoom in/out
        if ctrl && dy != 0.0 {
            let delta = if dy < 0.0 { 1.0 } else { -1.0 };
            let new_size = (font_size_scroll.get() + delta).clamp(6.0, 72.0);
            font_size_scroll.set(new_size);
            let _ = base_font_size_scroll; // keep for symmetry; reset via Ctrl+0 shortcut
            drawing_scroll.queue_draw();
            return glib::Propagation::Stop;
        }

        let (mouse_reporting, sgr) = session_scroll
            .try_borrow()
            .map(|s| {
                (
                    s.engine.mouse_reporting_enabled(),
                    s.engine.sgr_mouse_enabled(),
                )
            })
            .unwrap_or((false, false));

        if mouse_reporting && !shift {
            // Report wheel as mouse buttons (64 up, 65 down) at tracked pointer position.
            let (col, row) = pointer_cell_1based(
                &drawing_scroll,
                &metrics_scroll,
                &session_scroll,
                &last_pointer_scroll,
            )
            .unwrap_or((1, 1));
            let count = dy.abs().ceil().max(1.0) as usize;
            let button = if dy < 0.0 { 64 } else { 65 };
            let mut buf = Vec::new();
            for _ in 0..count {
                encode_mouse_event(&mut buf, button, col, row, true, sgr, false, mods);
                if !sgr {
                    // non-SGR wheel usually only press-like events
                } else {
                    // SGR wheel press; no separate release required by spec, but harmless
                }
            }
            if !buf.is_empty() {
                if let Ok(mut s) = session_scroll.try_borrow_mut() {
                    let _ = s.write(&buf);
                }
            }
            return glib::Propagation::Stop;
        }

        if dy == 0.0 {
            return glib::Propagation::Proceed;
        }
        let lines = dy.abs().ceil().max(1.0) as usize * 3;
        if let Ok(mut s) = session_scroll.try_borrow_mut() {
            if dy < 0.0 {
                s.engine.scroll_display_up(lines);
            } else {
                s.engine.scroll_display_down(lines);
            }
        }
        drawing_scroll.queue_draw();
        glib::Propagation::Stop
    });
    drawing_area.add_controller(scroll_controller);

    // Forward secondary (right) mouse button to PTY when mouse reporting is enabled
    // (e.g. TUI apps like tfm with mouse capture). This allows in-app context menus.
    let secondary_click = GestureClick::new();
    secondary_click.set_button(gdk::BUTTON_SECONDARY);
    let session_sec_press = session_rc.clone();
    let metrics_sec_press = metrics.clone();
    secondary_click.connect_pressed(move |_gesture, _n, x, y| {
        let (mouse_reporting, sgr) = session_sec_press
            .try_borrow()
            .map(|s| {
                (
                    s.engine.mouse_reporting_enabled(),
                    s.engine.sgr_mouse_enabled(),
                )
            })
            .unwrap_or((false, false));
        if !mouse_reporting {
            return;
        }
        let modifier = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state())
            .unwrap_or(gdk::ModifierType::empty());
        let pos = point_to_cell(x, y, &metrics_sec_press, &session_sec_press);
        if let (Some(p), Ok(mut s)) = (pos, session_sec_press.try_borrow_mut()) {
            let col = (p.col as u16).saturating_add(1).max(1);
            let row_vp = p.row + s.engine.display_offset() as i32;
            let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
            let mut buf = Vec::new();
            encode_mouse_event(&mut buf, 2, col, row, true, sgr, false, modifier);
            let _ = s.write(&buf);
        }
    });
    let session_sec_release = session_rc.clone();
    let metrics_sec_release = metrics.clone();
    secondary_click.connect_released(move |_gesture, _n, x, y| {
        let (mouse_reporting, sgr) = session_sec_release
            .try_borrow()
            .map(|s| {
                (
                    s.engine.mouse_reporting_enabled(),
                    s.engine.sgr_mouse_enabled(),
                )
            })
            .unwrap_or((false, false));
        if !mouse_reporting {
            return;
        }
        let modifier = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state())
            .unwrap_or(gdk::ModifierType::empty());
        let pos = point_to_cell(x, y, &metrics_sec_release, &session_sec_release);
        if let (Some(p), Ok(mut s)) = (pos, session_sec_release.try_borrow_mut()) {
            let col = (p.col as u16).saturating_add(1).max(1);
            let row_vp = p.row + s.engine.display_offset() as i32;
            let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
            let mut buf = Vec::new();
            encode_mouse_event(&mut buf, 2, col, row, false, sgr, false, modifier);
            let _ = s.write(&buf);
        }
    });
    drawing_area.add_controller(secondary_click);

    // Forward middle mouse button to PTY when mouse reporting is enabled.
    let middle_click = GestureClick::new();
    middle_click.set_button(gdk::BUTTON_MIDDLE);
    let session_mid_press = session_rc.clone();
    let metrics_mid_press = metrics.clone();
    middle_click.connect_pressed(move |_gesture, _n, x, y| {
        let (mouse_reporting, sgr) = session_mid_press
            .try_borrow()
            .map(|s| {
                (
                    s.engine.mouse_reporting_enabled(),
                    s.engine.sgr_mouse_enabled(),
                )
            })
            .unwrap_or((false, false));
        if !mouse_reporting {
            return;
        }
        let modifier = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state())
            .unwrap_or(gdk::ModifierType::empty());
        let pos = point_to_cell(x, y, &metrics_mid_press, &session_mid_press);
        if let (Some(p), Ok(mut s)) = (pos, session_mid_press.try_borrow_mut()) {
            let col = (p.col as u16).saturating_add(1).max(1);
            let row_vp = p.row + s.engine.display_offset() as i32;
            let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
            let mut buf = Vec::new();
            encode_mouse_event(&mut buf, 1, col, row, true, sgr, false, modifier);
            let _ = s.write(&buf);
        }
    });
    let session_mid_release = session_rc.clone();
    let metrics_mid_release = metrics.clone();
    middle_click.connect_released(move |_gesture, _n, x, y| {
        let (mouse_reporting, sgr) = session_mid_release
            .try_borrow()
            .map(|s| {
                (
                    s.engine.mouse_reporting_enabled(),
                    s.engine.sgr_mouse_enabled(),
                )
            })
            .unwrap_or((false, false));
        if !mouse_reporting {
            return;
        }
        let modifier = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state())
            .unwrap_or(gdk::ModifierType::empty());
        let pos = point_to_cell(x, y, &metrics_mid_release, &session_mid_release);
        if let (Some(p), Ok(mut s)) = (pos, session_mid_release.try_borrow_mut()) {
            let col = (p.col as u16).saturating_add(1).max(1);
            let row_vp = p.row + s.engine.display_offset() as i32;
            let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
            let mut buf = Vec::new();
            encode_mouse_event(&mut buf, 1, col, row, false, sgr, false, modifier);
            let _ = s.write(&buf);
        }
    });
    drawing_area.add_controller(middle_click);

    // Poll PTY output and redraw; handle terminal events (bell/clipboard) and update title.
    let drawing_poll = drawing_area.clone();
    let session_poll = session_rc.clone();
    let title_poll = title_label.clone();
    let last_title: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    let alive = Rc::new(Cell::new(true));
    let alive_poll = alive.clone();
    let attention: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let attention_poll = attention.clone();
    glib::timeout_add_local(Duration::from_millis(16), move || {
        if !alive_poll.get() {
            return ControlFlow::Break;
        }
        if let Ok(mut s) = session_poll.try_borrow_mut() {
            let _ = s.poll(Duration::from_millis(0));
        }

        // Handle terminal events (bell, OSC 52 clipboard store/load requests).
        let (bell, clipboard_events) = session_poll
            .try_borrow()
            .map(|s| (s.engine.take_bell(), s.engine.take_clipboard_events()))
            .unwrap_or((false, Vec::new()));
        if bell && !drawing_poll.has_focus() {
            attention_poll.set(true);
        }
        if !clipboard_events.is_empty() {
            if let Some(display) = gdk::Display::default() {
                let clipboard = display.clipboard();
                let primary = display.primary_clipboard();
                for ev in clipboard_events {
                    match ev {
                        TerminalClipboardEvent::Store {
                            clipboard: ty,
                            text,
                        } => match ty {
                            ClipboardType::Clipboard => clipboard.set_text(&text),
                            ClipboardType::Selection => primary.set_text(&text),
                        },
                        TerminalClipboardEvent::Load { .. } => {
                            // OSC 52 clipboard load response path not yet wired.
                        }
                    }
                }
            }
        }

        let focused = drawing_poll.has_focus();
        if focused {
            attention_poll.set(false);
        }
        let title = session_poll
            .try_borrow()
            .ok()
            .map(|s| {
                let base = s
                    .engine
                    .title()
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| "Termora".to_string());
                let mut t = match s.state() {
                    crate::session::SessionState::Exited => format!("{base} [exited]"),
                    crate::session::SessionState::Failed => format!("{base} [failed]"),
                    crate::session::SessionState::Running => base,
                };
                if attention_poll.get() && s.state() == crate::session::SessionState::Running {
                    t.push_str(" [!]");
                }
                t
            })
            .unwrap_or_else(|| "Termora".to_string());
        if focused || attention_poll.get() {
            if let Ok(mut last) = last_title.try_borrow_mut() {
                if *last != title {
                    *last = title.clone();
                    title_poll.set_text(&title);
                }
            }
        } else if let Ok(s) = session_poll.try_borrow() {
            // Keep title updated for focused pane logic elsewhere; unfocused panes don't own label,
            // but refresh last cache if session ended.
            if s.state() != crate::session::SessionState::Running {
                if let Ok(mut last) = last_title.try_borrow_mut() {
                    if *last != title {
                        *last = title.clone();
                    }
                }
            }
        }
        drawing_poll.queue_draw();
        ControlFlow::Continue
    });

    // Register runtime for lifecycle/cleanup (e.g. pane close).
    if let Ok(mut st) = split_state.try_borrow_mut() {
        st.runtimes.push(PaneRuntime {
            drawing_area: drawing_area.clone(),
            alive: alive.clone(),
            session: session_rc.clone(),
        });
    }

    // Resize PTY when drawing area size changes.
    let session_resize = session_rc.clone();
    let metrics_resize = metrics.clone();
    drawing_area.connect_resize(move |_area, width, height| {
        let (cw, lh) = {
            let m = metrics_resize.borrow();
            (m.char_width.max(1.0), m.line_height.max(1.0))
        };
        let usable_width = (width as f64 - CONTENT_PADDING_X * 2.0).max(cw);
        let cols = (usable_width / cw).floor().max(2.0) as u16;
        let rows = ((height as f64) / lh).floor().max(2.0) as u16;
        if let Ok(mut s) = session_resize.try_borrow_mut() {
            let (cur_c, cur_r) = s.engine.size();
            if cur_c != cols || cur_r != rows {
                let _ = s.resize(cols, rows);
            }
        }
    });

    // Drag source (text/paths out).
    let drag_source = DragSource::new();
    drag_source.set_actions(gdk::DragAction::COPY);
    let session_src = session_rc.clone();
    let selection_src = selection_rc.clone();
    let metrics_src = metrics.clone();
    drag_source.connect_prepare(move |_src, x, y| {
        let current_modifiers = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.keyboard())
            .map(|k| k.modifier_state())
            .unwrap_or(gdk::ModifierType::empty());

        let mouse_reporting = session_src
            .try_borrow()
            .map(|s| s.engine.mouse_reporting_enabled())
            .unwrap_or(false);
        let shift = current_modifiers.contains(gdk::ModifierType::SHIFT_MASK);

        let (text, from_selection) = {
            let sel = selection_src.borrow();
            let has_completed_selection = !sel.active && sel.normalized().is_some();
            if has_completed_selection {
                let s = session_src.borrow();
                (selected_text(&s, &sel), true)
            } else if current_modifiers.contains(gdk::ModifierType::ALT_MASK)
                && (!mouse_reporting || shift)
            {
                let s = session_src.borrow();
                (text_at_point_for_path(x, y, &s, &metrics_src), false)
            } else {
                (None, false)
            }
        };

        let text = text?;

        let paths = selected_existing_paths(&text);
        if paths.is_empty() {
            if from_selection {
                eprintln!(
                    "termora: drag-out text selection (no existing file paths): {:?}",
                    text
                );
                let bytes_text = glib::Bytes::from_owned(text.into_bytes());
                return Some(gdk::ContentProvider::for_bytes(
                    "text/plain;charset=utf-8",
                    &bytes_text,
                ));
            }
            return None;
        }

        let uri_text = paths_to_uri_list(&paths);
        eprintln!(
            "termora: drag-out {} path(s): {:?} -> {:?}",
            paths.len(),
            paths,
            uri_text
        );
        let full_paths_text = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("\n");
        let bytes_text_full = glib::Bytes::from_owned(full_paths_text.into_bytes());
        let bytes_uri = glib::Bytes::from_owned(uri_text.into_bytes());
        let providers = vec![
            gdk::ContentProvider::for_bytes("text/uri-list", &bytes_uri),
            gdk::ContentProvider::for_bytes("text/plain;charset=utf-8", &bytes_text_full),
        ];
        Some(gdk::ContentProvider::new_union(&providers))
    });
    drawing_area.add_controller(drag_source);

    // Drop target: insert file paths as safely quoted text (no execution), or route to tfm.
    let drop_text = DropTarget::new(glib::types::Type::STRING, gdk::DragAction::COPY);
    let session_drop_text = session_rc.clone();
    drop_text.connect_drop(move |_target, value, _x, _y| {
        let Ok(text) = value.get::<String>() else {
            eprintln!("termora: drop received (unsupported non-string payload)");
            return false;
        };
        let paths = paths_from_uri_list_text(&text);
        if paths.is_empty() {
            eprintln!(
                "termora: drop text received but no file paths parsed: {:?}",
                text
            );
            return false;
        }
        eprintln!(
            "termora: inserting {} dropped path(s): {:?}",
            paths.len(),
            paths
        );
        insert_paths(&session_drop_text, &paths);
        true
    });
    drawing_area.add_controller(drop_text);

    let pane_box = GtkBox::new(Orientation::Vertical, 0);
    pane_box.set_hexpand(true);
    pane_box.set_vexpand(true);
    pane_box.add_css_class("termora-pane");
    pane_box.append(&drawing_area);

    // Visual focus indicator for split panes (only when split) and title updates.
    let pane_box_focus = pane_box.clone();
    let split_for_focus = split_state.clone();
    let title_for_focus = title_label.clone();
    let session_for_focus = session_rc.clone();
    drawing_area.connect_has_focus_notify(move |da| {
        let has_focus = da.has_focus();
        let show = has_focus
            && split_for_focus
                .try_borrow()
                .map(|s| s.is_split)
                .unwrap_or(false);
        if show {
            pane_box_focus.add_css_class("pane-focused");
        } else {
            pane_box_focus.remove_css_class("pane-focused");
        }
        if has_focus {
            let title = session_for_focus
                .try_borrow()
                .ok()
                .map(|s| {
                    let base = s
                        .engine
                        .title()
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| "Termora".to_string());
                    match s.state() {
                        crate::session::SessionState::Exited => format!("{base} [exited]"),
                        crate::session::SessionState::Failed => format!("{base} [failed]"),
                        crate::session::SessionState::Running => base,
                    }
                })
                .unwrap_or_else(|| "Termora".to_string());
            title_for_focus.set_text(&title);
        }
    });

    Some(Pane {
        widget: pane_box,
        drawing_area,
    })
}

pub fn build_ui(app: &Application, app_cfg: AppConfig) {
    let palette_rc = Rc::new(app_cfg.colors.clone());

    let root_holder = GtkBox::new(Orientation::Vertical, 0);
    root_holder.set_hexpand(true);
    root_holder.set_vexpand(true);
    let split_state = Rc::new(RefCell::new(SplitState {
        root_holder: root_holder.clone(),
        is_split: false,
        runtimes: Vec::new(),
    }));

    // Search UI (buffer search, acts on focused pane)
    let search_entry = gtk4::SearchEntry::new();
    search_entry.set_placeholder_text(Some("Search… (Enter: next, Shift+Enter: prev, Esc: close)"));
    search_entry.set_hexpand(false);
    search_entry.set_width_chars(28);
    search_entry.add_css_class("termora-search-entry");
    let search_container = GtkBox::new(Orientation::Horizontal, 0);
    search_container.append(&search_entry);
    search_container.set_visible(false);
    search_container.set_margin_end(110);
    search_container.add_css_class("termora-search");
    let search_ui_rc = Rc::new(SearchUi {
        entry: search_entry.clone(),
        container: search_container.clone(),
        last_match: Rc::new(RefCell::new(None)),
        query: Rc::new(RefCell::new(String::new())),
        target_area: Rc::new(RefCell::new(None)),
    });

    // Top area: dynamic title of focused pane + space for window controls.
    let title_label = gtk4::Label::new(Some("Termora"));
    title_label.set_halign(gtk4::Align::Start);
    title_label.set_valign(gtk4::Align::Center);
    title_label.set_hexpand(true);
    title_label.set_ellipsize(pango::EllipsizeMode::End);
    title_label.set_xalign(0.0);
    title_label.set_margin_start(12);
    title_label.add_css_class("termora-title-label");
    let title_label_rc = Rc::new(title_label.clone());

    let pane = match create_pane(
        &app_cfg,
        &palette_rc,
        &split_state,
        &title_label_rc,
        &search_ui_rc,
    ) {
        Some(p) => p,
        None => return,
    };
    root_holder.append(&pane.widget);
    // Initialize title from initial pane if available.
    // (will update on focus/poll)

    let top_bar = GtkBox::new(Orientation::Horizontal, 6);
    top_bar.set_size_request(-1, 30);
    top_bar.add_css_class("termora-top-inset");
    top_bar.append(&title_label);
    top_bar.append(&search_container);
    let content_box = GtkBox::new(Orientation::Vertical, 0);
    content_box.add_css_class("termora-surface-frame");
    content_box.append(&top_bar);
    content_box.append(&root_holder);

    let overlay = gtk4::Overlay::new();
    overlay.add_css_class("termora-overlay-root");
    overlay.set_child(Some(&content_box));

    // Traffic light style floating window controls at top-right.
    let controls_pill = GtkBox::new(Orientation::Horizontal, 4);
    controls_pill.add_css_class("termora-dynamic-island");

    let minimize_btn = gtk4::Button::from_icon_name("window-minimize-symbolic");
    minimize_btn.add_css_class("flat");
    minimize_btn.add_css_class("island-btn");
    minimize_btn.add_css_class("minimize");
    let maximize_btn = gtk4::Button::from_icon_name("window-maximize-symbolic");
    maximize_btn.add_css_class("flat");
    maximize_btn.add_css_class("island-btn");
    maximize_btn.add_css_class("maximize");
    let close_btn = gtk4::Button::from_icon_name("window-close-symbolic");
    close_btn.add_css_class("flat");
    close_btn.add_css_class("island-btn");
    close_btn.add_css_class("close");

    controls_pill.append(&minimize_btn);
    controls_pill.append(&maximize_btn);
    controls_pill.append(&close_btn);

    let controls_handle = gtk4::WindowHandle::new();
    controls_handle.set_child(Some(&controls_pill));
    controls_handle.set_halign(gtk4::Align::End);
    controls_handle.set_valign(gtk4::Align::Start);
    controls_handle.set_margin_top(9);
    controls_handle.set_margin_end(10);
    overlay.add_overlay(&controls_handle);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Termora")
        .default_width(900)
        .default_height(600)
        .child(&overlay)
        .build();
    window.set_size_request(360, 220);
    window.add_css_class("termora-window");

    let empty_titlebar = GtkBox::new(Orientation::Horizontal, 0);
    empty_titlebar.set_visible(false);
    window.set_titlebar(Some(&empty_titlebar));

    let win_min = window.clone();
    minimize_btn.connect_clicked(move |_| {
        win_min.minimize();
    });
    let win_max = window.clone();
    maximize_btn.connect_clicked(move |_| {
        if win_max.is_maximized() {
            win_max.unmaximize();
        } else {
            win_max.maximize();
        }
    });
    let win_close = window.clone();
    close_btn.connect_clicked(move |_| {
        win_close.close();
    });

    if let Some(display) = gdk::Display::default() {
        let bg = Rgb::from(palette_rc.background);
        let bg_css = format!("rgb({},{},{})", bg.r, bg.g, bg.b);
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(&format!(
            "window.termora-window, window.termora-window.background {{ \
                background-color: transparent; \
                border: none; \
                box-shadow: none; \
                outline: none; \
             }} \
             .termora-overlay-root {{ background-color: transparent; }} \
             .termora-surface-frame {{ \
                background-color: {bg}; \
                background-image: none; \
                border-radius: 12px; \
                overflow: hidden; \
                border: none; \
                box-shadow: none; \
             }} \
             .termora-top-inset {{ \
                background-color: {bg}; \
                background-image: none; \
                opacity: 1; \
             }} \
             .termora-title-label {{ color: rgba(220,220,220,0.92); font-size: 12px; }} \
             .termora-surface {{ background-color: transparent; }} \
             .termora-pane {{ border: 1px solid transparent; border-radius: 6px; }} \
             .termora-pane.pane-focused {{ border-color: rgba(122, 162, 247, 0.85); }} \
             .termora-dynamic-island {{ \
                background: transparent; background-image: none; \
                border-radius: 0; \
                padding: 0; \
                margin: 0; \
                border: none; \
                box-shadow: none; \
             }} \
             .termora-dynamic-island .island-btn {{ \
                min-height: 14px; min-width: 14px; padding: 0; margin: 0; \
                border-radius: 999px; border: none; box-shadow: none; \
                background-image: none; outline: none; \
                -gtk-icon-size: 0px; \
                color: transparent; \
             }} \
             .termora-dynamic-island .island-btn.close {{ background-color: #ff5f57; }} \
             .termora-dynamic-island .island-btn.minimize {{ background-color: #febc2e; }} \
             .termora-dynamic-island .island-btn.maximize {{ background-color: #28c840; }} \
             .termora-dynamic-island .island-btn:hover {{ filter: brightness(0.92); }} \
             .termora-dynamic-island .island-btn:active {{ filter: brightness(0.85); }} \
             paned > separator {{ background-color: rgba(255,255,255,0.08); min-width: 2px; min-height: 2px; }} \
             .termora-search {{ margin-top: 2px; margin-bottom: 2px; }} \
             .termora-search-entry, .termora-search-entry text, .termora-search-entry entry {{ \
                background-color: rgba(255,255,255,0.08); \
                color: rgba(235,235,235,0.95); \
                caret-color: rgba(235,235,235,0.95); \
                border: 1px solid rgba(255,255,255,0.16); \
                border-radius: 6px; \
                box-shadow: none; \
                min-height: 22px; \
             }} \
             .termora-search-entry:focus {{ border-color: rgba(122, 162, 247, 0.85); }} \
             .termora-search-entry placeholder {{ color: rgba(220,220,220,0.45); }}",
            bg = bg_css
        ));
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    // Wire search UI behavior
    {
        let search_ui_changed = search_ui_rc.clone();
        search_entry.connect_changed(move |_entry| {
            // Query text changed; clear stale match highlight until next search action.
            *search_ui_changed.last_match.borrow_mut() = None;
            *search_ui_changed.target_area.borrow_mut() = None;
        });
        let split_for_search = split_state.clone();
        let search_ui_search = search_ui_rc.clone();
        search_entry.connect_activate(move |entry| {
            let query = entry.text().to_string();
            perform_search(&split_for_search, &search_ui_search, &query, true);
        });
        let split_for_stop = split_state.clone();
        let search_ui_stop = search_ui_rc.clone();
        search_entry.connect_stop_search(move |_entry| {
            search_ui_stop.container.set_visible(false);
            *search_ui_stop.last_match.borrow_mut() = None;
            *search_ui_stop.target_area.borrow_mut() = None;
            search_ui_stop.query.borrow_mut().clear();
            focus_focused_or_first_pane(&split_for_stop);
        });
        let search_key = gtk4::EventControllerKey::new();
        let split_for_key_search = split_state.clone();
        let search_ui_key = search_ui_rc.clone();
        search_key.connect_key_pressed(move |_ctrl, keyval, _kc, modifier| {
            use gtk4::gdk::Key;
            if keyval == Key::Escape {
                search_ui_key.container.set_visible(false);
                *search_ui_key.last_match.borrow_mut() = None;
                *search_ui_key.target_area.borrow_mut() = None;
                search_ui_key.query.borrow_mut().clear();
                focus_focused_or_first_pane(&split_for_key_search);
                return glib::Propagation::Stop;
            }
            if (keyval == Key::Return || keyval == Key::KP_Enter)
                && modifier.contains(gdk::ModifierType::SHIFT_MASK)
            {
                let query = search_ui_key.entry.text().to_string();
                perform_search(&split_for_key_search, &search_ui_key, &query, false);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        search_entry.add_controller(search_key);
    }

    window.present();
    pane.drawing_area.grab_focus();
}

fn point_to_cell(
    x: f64,
    y: f64,
    metrics: &Rc<RefCell<CellMetrics>>,
    session: &Rc<RefCell<TerminalSession>>,
) -> Option<CellPos> {
    let m = metrics.borrow();
    let sess = session.borrow();
    let (cols, rows) = sess.engine.size();
    if m.char_width <= 0.0 || m.line_height <= 0.0 {
        return None;
    }
    let x = (x - CONTENT_PADDING_X).max(0.0);
    let col = (x / m.char_width).floor() as i32;
    let viewport_row = (y / m.line_height).floor() as i32;
    let col = col.clamp(0, (cols as i32).saturating_sub(1));
    let viewport_row = viewport_row.clamp(0, (rows as i32).saturating_sub(1));
    let display_offset = sess.engine.display_offset() as i32;
    // Convert viewport row to absolute grid line (stable across scrollback scrolling).
    let grid_row = viewport_row - display_offset;
    Some(CellPos { row: grid_row, col })
}

fn text_at_point_for_path(
    x: f64,
    y: f64,
    session: &TerminalSession,
    metrics: &Rc<RefCell<CellMetrics>>,
) -> Option<String> {
    let m = metrics.borrow();
    let (cols, rows) = session.engine.size();
    if m.char_width <= 0.0 || m.line_height <= 0.0 || cols == 0 || rows == 0 {
        return None;
    }
    let x = (x - CONTENT_PADDING_X).max(0.0);
    let col = ((x / m.char_width).floor() as i32).clamp(0, cols.saturating_sub(1) as i32) as usize;
    let row = ((y / m.line_height).floor() as i32).clamp(0, rows.saturating_sub(1) as i32) as usize;
    drop(m);

    let line = session.engine.viewport_line_text(row)?;
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let idx = col.min(chars.len().saturating_sub(1));

    // 1) Try whitespace-delimited token around cursor (handles typical `ls` output).
    if let Some(tok) = token_at_char_index(&chars, idx) {
        let trimmed = tok
            .trim()
            .trim_matches(|c| c == '\'' || c == '"' || c == '`' || c == ',');
        if !trimmed.is_empty() {
            let candidate = trimmed.to_string();
            if !selected_existing_paths(&candidate).is_empty() {
                return Some(candidate);
            }
        }
    }

    // 2) Try all whitespace-delimited tokens on the line (e.g. `ls` horizontal output)
    // so Alt+drag can pick up multiple files at once when several resolve.
    let line_tokens = line
        .split_whitespace()
        .map(|t| {
            t.trim()
                .trim_matches(|c| c == '\'' || c == '"' || c == '`' || c == ',')
                .to_string()
        })
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if !line_tokens.is_empty() && selected_existing_paths(&line_tokens).len() > 1 {
        return Some(line_tokens);
    }

    // 3) Try the full trimmed line (useful for absolute paths shown alone).
    let trimmed_line = line
        .trim()
        .trim_matches(|c| c == '\'' || c == '"' || c == '`');
    if !trimmed_line.is_empty() && !selected_existing_paths(trimmed_line).is_empty() {
        return Some(trimmed_line.to_string());
    }

    None
}

fn token_at_char_index(chars: &[char], idx: usize) -> Option<String> {
    if chars.is_empty() {
        return None;
    }
    let mut i = idx.min(chars.len() - 1);
    if chars[i].is_whitespace() {
        // If on whitespace, look left then right for a nearby token.
        if i > 0 && !chars[i - 1].is_whitespace() {
            i -= 1;
        } else {
            let mut r = i + 1;
            while r < chars.len() && chars[r].is_whitespace() {
                r += 1;
            }
            if r >= chars.len() || chars[r].is_whitespace() {
                return None;
            }
            i = r;
        }
    }
    let mut start = i;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let mut end = i + 1;
    while end < chars.len() && !chars[end].is_whitespace() {
        end += 1;
    }
    if start >= end {
        None
    } else {
        Some(chars[start..end].iter().collect())
    }
}

fn selected_text(session: &TerminalSession, selection: &Selection) -> Option<String> {
    let (s, e) = selection.normalized()?;
    let (cols, _rows) = session.engine.size();
    if cols == 0 {
        return None;
    }
    let mut out = String::new();
    for grid_row in s.row..=e.row {
        let c_start = if grid_row == s.row {
            s.col.max(0) as usize
        } else {
            0
        };
        let c_end = if grid_row == e.row {
            e.col.max(0) as usize
        } else {
            cols.saturating_sub(1) as usize
        };
        for c in c_start..=c_end.min(cols.saturating_sub(1) as usize) {
            if let Some(ch) = session.engine.grid_cell_char(grid_row, c) {
                out.push(ch);
            }
        }
        if grid_row != e.row {
            // Trim trailing spaces per intermediate line for cleaner text.
            while out.ends_with(' ') {
                out.pop();
            }
            out.push('\n');
        }
    }
    // Trim trailing spaces on final segment.
    while out.ends_with(' ') {
        out.pop();
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn selected_existing_paths(text: &str) -> Vec<std::path::PathBuf> {
    let mut paths = Vec::new();
    for raw in text.lines() {
        let line = raw
            .trim()
            .trim_matches(|c| c == '\'' || c == '"' || c == '`');
        if line.is_empty() {
            continue;
        }

        let mut candidates: Vec<String> = Vec::new();

        // 1) Try the full line as a single path candidate (supports explicit paths, URIs,
        // and bare names; also handles selections that are exactly one path).
        candidates.push(line.to_string());

        // 2) If the line contains whitespace, also try individual tokens so multi-file
        // selections like "a.md  b.md" can resolve each file.
        if line.contains(char::is_whitespace) {
            for tok in line.split_whitespace() {
                let t = tok
                    .trim()
                    .trim_matches(|c| c == '\'' || c == '"' || c == '`' || c == ',')
                    .to_string();
                if !t.is_empty() {
                    candidates.push(t);
                }
            }
        }

        for candidate in candidates {
            let path_str = if let Some(rest) = candidate.strip_prefix("file://") {
                percent_decode_uri_path(rest)
            } else if let Some(rest) = candidate.strip_prefix("~/") {
                if let Some(home) = dirs::home_dir() {
                    home.join(rest).to_string_lossy().into_owned()
                } else {
                    continue;
                }
            } else {
                candidate
            };

            let path = std::path::PathBuf::from(&path_str);
            if path.exists() {
                // Normalize to absolute path when possible for reliable file URI generation.
                let resolved = std::fs::canonicalize(&path).unwrap_or(path);
                if !paths.iter().any(|p| p == &resolved) {
                    paths.push(resolved);
                }
            }
        }
    }
    paths
}

fn paths_to_uri_list(paths: &[std::path::PathBuf]) -> String {
    let mut uris = Vec::new();
    for path in paths {
        if let Ok(uri) = glib::filename_to_uri(path, None) {
            uris.push(uri.to_string());
        } else {
            let p = path.to_string_lossy();
            uris.push(format!("file://{}", p.replace(' ', "%20")));
        }
    }
    if uris.is_empty() {
        String::new()
    } else {
        uris.join("\r\n") + "\r\n"
    }
}

/* GdkFileList provider omitted: type access varies across bindings; text/uri-list is provided for compatibility. */

fn json_escape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                for b in c.to_string().as_bytes() {
                    out.push_str(&format!("\\u00{:02x}", b));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn is_tfm_process(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let read_trimmed = |p: String| {
        std::fs::read_to_string(p)
            .ok()
            .map(|s| s.trim_end_matches(['\0', '\n', '\r']).to_string())
    };
    if let Some(comm) = read_trimmed(format!("/proc/{pid}/comm")) {
        let name = comm.rsplit('/').next().unwrap_or(comm.as_str()).trim();
        if name == "tfm" {
            return true;
        }
    }
    if let Some(cmdline) = read_trimmed(format!("/proc/{pid}/cmdline")) {
        let exe = cmdline.split('\0').next().unwrap_or("").trim();
        let name = exe.rsplit('/').next().unwrap_or(exe).trim();
        if name == "tfm" || name.starts_with("tfm-") || exe.ends_with("/tfm") {
            return true;
        }
    }
    false
}

fn session_supports_tfm_drop(session: &TerminalSession) -> bool {
    let Some(pid) = session.child_process_id() else {
        return false;
    };
    if is_tfm_process(pid) {
        return true;
    }
    // If shell is the direct child, tfm may be running as a descendant in the same session.
    // Best-effort: scan /proc for processes whose parent/session chain includes this pid and
    // whose command is tfm (cheap bounded scan).
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(fname) = fname.to_str() else {
            continue;
        };
        let Ok(other_pid) = fname.parse::<u32>() else {
            continue;
        };
        if other_pid == pid || !is_tfm_process(other_pid) {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{other_pid}/stat")) else {
            continue;
        };
        // format: pid (comm) state ppid ...
        let Some(end) = stat.rfind(") ") else {
            continue;
        };
        let rest = &stat[end + 2..];
        let mut parts = rest.split_whitespace();
        let _state = parts.next();
        let ppid: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if ppid == pid {
            return true;
        }
        // also check session id (sid) field: state ppid pgrp session ...
        let _pgrp = parts.next();
        let sid: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if sid == pid {
            return true;
        }
    }
    false
}

fn build_tfm_drop_payload(paths: &[String]) -> String {
    let mut json = String::from("{\"v\":1,\"type\":\"drop\",\"action\":\"copy\",\"paths\":[");
    for (i, p) in paths.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&json_escape_string(p));
    }
    json.push_str("]}");
    let b64 = base64::engine::general_purpose::STANDARD.encode(json.as_bytes());
    format!("\x1b[200~TFM_DROP:{b64}\x1b[201~")
}

fn insert_paths(session: &Rc<RefCell<TerminalSession>>, paths: &[String]) {
    if let Ok(mut s) = session.try_borrow_mut() {
        if session_supports_tfm_drop(&s) {
            let payload = build_tfm_drop_payload(paths);
            eprintln!(
                "termora: sending tfm drop payload for {} path(s)",
                paths.len()
            );
            let _ = s.write(payload.as_bytes());
            return;
        }
        let quoted = quote_posix_shell_paths(paths.iter().map(|s| s.as_str()));
        let _ = s.write(quoted.as_bytes());
    }
}

fn paths_from_uri_list_text(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|line| {
            if let Ok((path, _hostname)) = glib::filename_from_uri(line) {
                Some(path.to_string_lossy().into_owned())
            } else if let Some(rest) = line.strip_prefix("file://") {
                Some(percent_decode_uri_path(rest))
            } else if let Some(rest) = line.strip_prefix("file:") {
                Some(percent_decode_uri_path(rest))
            } else if line.starts_with('/') {
                Some(line.to_string())
            } else {
                None
            }
        })
        .collect()
}

fn percent_decode_uri_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn terminal_font_description(family: &str, size: f32) -> FontDescription {
    // Rendering font: primary monospace first, with symbol/nerd fallbacks.
    // Avoid non-monospace fallbacks to reduce layout distortion; grid metrics are measured separately.
    let family = family.trim();
    let fallback = "Symbols Nerd Font Mono, Symbols Nerd Font, DejaVu Sans Mono, monospace";
    let families = if family.is_empty() {
        fallback.to_string()
    } else if family.eq_ignore_ascii_case("monospace") {
        format!("monospace, {fallback}")
    } else {
        format!("{family}, {fallback}")
    };
    FontDescription::from_string(&format!("{families} {}", size.max(1.0)))
}

fn terminal_measure_font_description(family: &str, size: f32) -> FontDescription {
    // Measurement font: use primary configured family only for stable monospace cell metrics.
    let family = family.trim();
    let family = if family.is_empty() {
        "monospace"
    } else {
        family
    };
    FontDescription::from_string(&format!("{family} {}", size.max(1.0)))
}

/// Build (and cache) a Cairo surface for a kitty image.
///
/// Surfaces are keyed by image generation so a retransmitted image
/// invalidates its old surface while unchanged frames reuse the cached one.
fn kitty_surface(
    cache: &KittySurfaceCache,
    img: &crate::graphics::kitty::KittyImage,
) -> Option<Rc<gtk4::cairo::ImageSurface>> {
    let key = img.generation;
    {
        let cache = cache.borrow();
        if let Some(surface) = cache.get(&key) {
            return Some(surface.clone());
        }
    }
    let w = img.width.max(1) as i32;
    let h = img.height.max(1) as i32;
    let stride = gtk4::cairo::Format::ARgb32
        .stride_for_width(w as u32)
        .ok()?;
    let mut surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h).ok()?;
    {
        let mut data = surface.data().ok()?;
        for y in 0..h as usize {
            let src_row = y * img.width.max(1) as usize * 4;
            let dst_row = y * stride as usize;
            for x in 0..w as usize {
                let s = src_row + x * 4;
                if s + 3 >= img.rgba.len() {
                    continue;
                }
                let (r, g, b, a) = (
                    img.rgba[s] as u32,
                    img.rgba[s + 1] as u32,
                    img.rgba[s + 2] as u32,
                    img.rgba[s + 3] as u32,
                );
                // Cairo ARGB32 is premultiplied, little-endian BGRA in memory.
                let d = dst_row + x * 4;
                data[d] = ((b * a) / 255) as u8;
                data[d + 1] = ((g * a) / 255) as u8;
                data[d + 2] = ((r * a) / 255) as u8;
                data[d + 3] = a as u8;
            }
        }
    }
    surface.flush();
    let surface = Rc::new(surface);
    {
        let mut cache = cache.borrow_mut();
        if cache.len() > 64 {
            // Clients are expected to delete images they no longer need; this
            // is only a safety net against unbounded growth.
            cache.clear();
        }
        cache.insert(key, surface.clone());
    }
    Some(surface)
}

fn draw_terminal(cr: &gtk4::cairo::Context, width: i32, height: i32, ctx: &DrawContext<'_>) {
    // Clip to bottom-rounded corners to match the window frame.
    rounded_rect_bottom(cr, 0.0, 0.0, width as f64, height as f64, 12.0);
    cr.clip();

    let bg = Rgb::from(ctx.palette.background);
    cr.set_source_rgb(sr(bg.r), sr(bg.g), sr(bg.b));
    cr.rectangle(0.0, 0.0, width as f64, height as f64);
    let _ = cr.fill();

    let layout = pangocairo::functions::create_layout(cr);
    let current_font_size = ctx.font_size.get().max(1.0);
    let measure_desc = terminal_measure_font_description(ctx.font_family, current_font_size);
    let base_desc = terminal_font_description(ctx.font_family, current_font_size);

    // Measure cell metrics from 'M' using primary font only (stable grid).
    layout.set_font_description(Some(&measure_desc));
    layout.set_text("M");
    layout.set_attributes(None);
    let (mw, mh) = layout.pixel_size();
    if mw > 0 && mh > 0 {
        let mut m = ctx.metrics.borrow_mut();
        m.char_width = mw as f64;
        m.line_height = mh as f64;
    }

    // Use rendering font (with symbol fallbacks) for drawing text.
    layout.set_font_description(Some(&base_desc));

    let (m_w, m_h) = {
        let m = ctx.metrics.borrow();
        (m.char_width.max(1.0), m.line_height.max(1.0))
    };

    // Keep PTY/grid size in sync with current measured cell metrics.
    let usable_width = (width as f64 - CONTENT_PADDING_X * 2.0).max(m_w);
    let desired_cols = (usable_width / m_w).floor().max(2.0) as u16;
    let desired_rows = ((height as f64) / m_h).floor().max(2.0) as u16;
    if let Ok(mut s) = ctx.session.try_borrow_mut() {
        let (cur_c, cur_r) = s.engine.size();
        if cur_c != desired_cols || cur_r != desired_rows {
            let _ = s.resize(desired_cols, desired_rows);
        }
    }

    let s = match ctx.session.try_borrow() {
        Ok(s) => s,
        Err(_) => return,
    };
    let (cols_u16, rows_u16) = s.engine.size();
    let (cols, rows) = (cols_u16 as usize, rows_u16 as usize);
    let (cursor_line, cursor_col) = s.engine.cursor();
    let display_offset = s.engine.display_offset();
    let history_size = s.engine.history_size();
    let sel = ctx.selection.borrow();
    let default_bg = Rgb::from(ctx.palette.background);
    let viewport = s.engine.render_viewport(ctx.palette);

    // Collect kitty images to paint over the text: unicode placeholders first
    // (they encode their own position inside the image), then direct
    // placements anchored at a cell.
    let mut kitty_draws: Vec<(
        std::sync::Arc<crate::graphics::kitty::KittyImage>,
        i32,
        i32,
        u32,
        u32,
    )> = Vec::new();
    {
        // (id, origin col, origin row) -> (image, max column, max row seen)
        type GridEntry = (std::sync::Arc<crate::graphics::kitty::KittyImage>, u32, u32);
        let mut placeholders: std::collections::HashMap<(u32, i32, i32), GridEntry> =
            std::collections::HashMap::new();
        for (r, row_cells) in viewport.iter().enumerate() {
            for (c, cell) in row_cells.iter().enumerate() {
                let Some(ph) = cell.placeholder else { continue };
                let id = ph.image_id((cell.fg.r, cell.fg.g, cell.fg.b));
                let origin_col = c as i32 - ph.col as i32;
                let origin_row = r as i32 - ph.row as i32;
                if let Some(img) = s.engine.kitty_image(id) {
                    let entry = placeholders
                        .entry((id, origin_col, origin_row))
                        .or_insert_with(|| (img, 0, 0));
                    entry.1 = entry.1.max(ph.col as u32);
                    entry.2 = entry.2.max(ph.row as u32);
                }
            }
        }
        for ((_, origin_col, origin_row), (img, max_col, max_row)) in placeholders {
            // The placeholder grid is authoritative: clients size their image
            // to whole cells and assume their own font metrics.
            kitty_draws.push((img, origin_col, origin_row, max_col + 1, max_row + 1));
        }
        for p in s.engine.kitty_placements() {
            let Some(img) = s.engine.kitty_image(p.image_id) else {
                continue;
            };
            let (cols, rows) = if p.cols > 0 && p.rows > 0 {
                (p.cols, p.rows)
            } else {
                (
                    ((img.width as f64 / m_w).ceil() as u32).max(1),
                    ((img.height as f64 / m_h).ceil() as u32).max(1),
                )
            };
            let viewport_row = p.row + display_offset as i32;
            kitty_draws.push((img, p.col, viewport_row, cols, rows));
        }
    }
    drop(s);

    // Current search match highlight (on matched pane while search UI visible).
    let search_match: Option<(i32, usize, usize)> = if ctx.search_ui.container.is_visible() {
        let is_target = ctx
            .search_ui
            .target_area
            .borrow()
            .as_ref()
            .is_some_and(|t| t == ctx.drawing_area)
            || ctx.drawing_area.has_focus();
        if !is_target {
            None
        } else {
            let q = ctx.search_ui.query.borrow();
            let qlen = q.chars().count();
            if qlen == 0 {
                None
            } else {
                ctx.search_ui
                    .last_match
                    .borrow()
                    .map(|(line, col)| (line, col, qlen))
            }
        }
    } else {
        None
    };

    // Clip drawing to terminal content area to avoid visual overflow.
    let content_w = (width as f64 - CONTENT_PADDING_X * 2.0).max(0.0);
    let content_h = height as f64;
    let _ = cr.save();
    cr.rectangle(CONTENT_PADDING_X, 0.0, content_w, content_h);
    cr.clip();

    for (r, row_cells) in viewport.iter().enumerate().take(rows) {
        if row_cells.is_empty() {
            continue;
        }
        let y = r as f64 * m_h;

        // 1) Draw cell backgrounds (and selection highlight overlay).
        let mut c = 0usize;
        while c < cols.min(row_cells.len()) {
            let cell = &row_cells[c];
            if cell.style.wide_char_spacer {
                c += 1;
                continue;
            }
            let cell_w_units = if cell.style.wide_char { 2 } else { 1 };
            let x = CONTENT_PADDING_X + c as f64 * m_w;
            let w = m_w * cell_w_units as f64;

            // Draw background if different from terminal default background.
            if cell.bg != default_bg {
                cr.set_source_rgb(sr(cell.bg.r), sr(cell.bg.g), sr(cell.bg.b));
                cr.rectangle(x, y, w, m_h);
                let _ = cr.fill();
            }

            // Selection and search highlights.
            let grid_row = r as i32 - display_offset as i32;
            for cc in c..(c + cell_w_units).min(cols) {
                let mut drew = false;
                if let Some((mline, mcol, mlen)) = search_match {
                    if grid_row == mline && cc >= mcol && cc < mcol + mlen {
                        cr.set_source_rgba(0.95, 0.75, 0.20, 0.45);
                        cr.rectangle(CONTENT_PADDING_X + cc as f64 * m_w, y, m_w, m_h);
                        let _ = cr.fill();
                        drew = true;
                    }
                }
                if sel.contains_grid(grid_row, cc as i32) {
                    // Blend selection over search highlight if overlapping.
                    cr.set_source_rgba(0.25, 0.45, 0.85, if drew { 0.28 } else { 0.30 });
                    cr.rectangle(CONTENT_PADDING_X + cc as f64 * m_w, y, m_w, m_h);
                    let _ = cr.fill();
                }
            }
            c += cell_w_units;
        }

        // 2) Draw text runs with attributes.
        let mut c = 0usize;
        while c < cols.min(row_cells.len()) {
            let cell = &row_cells[c];
            if cell.style.wide_char_spacer || cell.style.hidden || cell.c == ' ' {
                c += 1;
                continue;
            }
            if cell.placeholder.is_some() {
                // Kitty unicode placeholder: the image is painted over it.
                c += 1;
                continue;
            }

            // Build a run of cells with identical text style/colors starting at c.
            let start = c;
            let fg = cell.fg;
            let style_key = (
                cell.style.bold,
                cell.style.italic,
                cell.style.dim,
                cell.style.strikeout,
                cell.style.has_any_underline() || cell.hyperlink.is_some(),
                cell.underline_color,
                cell.hyperlink.is_some(),
            );
            let mut text = String::new();
            let mut run_cells = 0usize;
            while c < cols.min(row_cells.len()) {
                let cc = &row_cells[c];
                if cc.style.wide_char_spacer {
                    c += 1;
                    continue;
                }
                if cc.style.hidden || cc.c == ' ' || cc.placeholder.is_some() {
                    break;
                }
                let k = (
                    cc.style.bold,
                    cc.style.italic,
                    cc.style.dim,
                    cc.style.strikeout,
                    cc.style.has_any_underline() || cc.hyperlink.is_some(),
                    cc.underline_color,
                    cc.hyperlink.is_some(),
                );
                if cc.fg != fg || k != style_key {
                    break;
                }
                text.push(cc.c);
                let adv = if cc.style.wide_char { 2 } else { 1 };
                run_cells += adv;
                c += adv;
            }
            if text.is_empty() {
                c = start + 1;
                continue;
            }

            let mut desc = base_desc.clone();
            if style_key.0 {
                desc.set_weight(Weight::Bold);
            }
            if style_key.1 {
                desc.set_style(pango::Style::Italic);
            }
            layout.set_font_description(Some(&desc));

            let attrs = AttrList::new();
            if style_key.4 {
                // Underline: prefer underline color if available; choose style for variant from start cell.
                let sc = &row_cells[start];
                let ul = if sc.style.double_underline {
                    Underline::Double
                } else if sc.style.undercurl || sc.style.dotted_underline {
                    // Pango has Error/Low; approximate curly/dotted.
                    Underline::Error
                } else {
                    Underline::Single
                };
                let mut a = AttrInt::new_underline(ul).upcast();
                a.set_start_index(0);
                a.set_end_index(u32::MAX);
                attrs.insert(a);
                if let Some(uc) = sc.underline_color {
                    let mut ca = AttrColor::new_underline_color(
                        uc.r as u16 * 257,
                        uc.g as u16 * 257,
                        uc.b as u16 * 257,
                    )
                    .upcast();
                    ca.set_start_index(0);
                    ca.set_end_index(u32::MAX);
                    attrs.insert(ca);
                }
            }
            if style_key.3 {
                let mut a = AttrInt::new_strikethrough(true).upcast();
                a.set_start_index(0);
                a.set_end_index(u32::MAX);
                attrs.insert(a);
                let mut ca = AttrColor::new_strikethrough_color(
                    fg.r as u16 * 257,
                    fg.g as u16 * 257,
                    fg.b as u16 * 257,
                )
                .upcast();
                ca.set_start_index(0);
                ca.set_end_index(u32::MAX);
                attrs.insert(ca);
            }
            layout.set_attributes(Some(&attrs));
            layout.set_text(&text);

            let x = CONTENT_PADDING_X + start as f64 * m_w;
            cr.set_source_rgb(sr(fg.r), sr(fg.g), sr(fg.b));
            cr.move_to(x, y);
            pangocairo::functions::show_layout(cr, &layout);
            layout.set_attributes(None);
            let _ = run_cells;
        }
    }

    // Kitty graphics: paint transmitted images at their placement rectangles.
    for (img, col, row, cols, rows) in std::mem::take(&mut kitty_draws) {
        if row + rows as i32 <= 0 || row >= rows_u16 as i32 || cols == 0 || rows == 0 {
            continue;
        }
        let px = CONTENT_PADDING_X + col as f64 * m_w;
        let py = row as f64 * m_h;
        let cell_box_w = cols as f64 * m_w;
        let cell_box_h = rows as f64 * m_h;
        if cell_box_w < 1.0 || cell_box_h < 1.0 {
            continue;
        }
        let Some(surface) = kitty_surface(ctx.kitty_cache, &img) else {
            continue;
        };
        // Fit the image into the cell box while preserving its aspect ratio:
        // the client and the terminal may disagree slightly on cell metrics.
        let img_aspect = img.width.max(1) as f64 / img.height.max(1) as f64;
        let (pw, ph) = if cell_box_w / cell_box_h > img_aspect {
            (cell_box_h * img_aspect, cell_box_h)
        } else {
            (cell_box_w, cell_box_w / img_aspect)
        };
        let (px, py) = (px + (cell_box_w - pw) / 2.0, py + (cell_box_h - ph) / 2.0);
        let _ = cr.save();
        cr.rectangle(px, py, pw, ph);
        cr.clip();
        cr.translate(px, py);
        cr.scale(pw / img.width.max(1) as f64, ph / img.height.max(1) as f64);
        let _ = cr.set_source_surface(&*surface, 0.0, 0.0);
        let pattern = cr.source();
        pattern.set_filter(gtk4::cairo::Filter::Best);
        let _ = cr.set_source(&pattern);
        let _ = cr.paint();
        let _ = cr.restore();
    }

    let _ = cr.restore();

    // Cursor
    if display_offset == 0 && cursor_line >= 0 && (cursor_line as usize) < rows && cursor_col < cols
    {
        let x = CONTENT_PADDING_X + cursor_col as f64 * m_w;
        let y = cursor_line as f64 * m_h;
        // draw cursor within frame clip (already restored content clip)
        let cursor_rgb = Rgb::from(ctx.palette.cursor);
        cr.set_source_rgba(sr(cursor_rgb.r), sr(cursor_rgb.g), sr(cursor_rgb.b), 0.75);
        cr.rectangle(x, y, m_w.max(2.0), m_h.max(2.0));
        let _ = cr.stroke();
    }

    // Simple scroll position indicator when scrollback/history is available.
    if history_size > 0 {
        let total = history_size + rows;
        let view_h = height as f64 - 8.0;
        if view_h > 20.0 && total > rows {
            let track_x = width as f64 - 6.0;
            let track_y = 4.0;
            let track_h = view_h;
            let thumb_h = ((rows as f64 / total as f64) * track_h).clamp(18.0, track_h);
            let max_off = history_size as f64;
            let off_from_bottom = display_offset as f64;
            let top_ratio = ((max_off - off_from_bottom) / max_off).clamp(0.0, 1.0);
            let thumb_y = track_y + top_ratio * (track_h - thumb_h);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.12);
            cr.rectangle(track_x, track_y, 3.0, track_h);
            let _ = cr.fill();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.35);
            cr.rectangle(track_x, thumb_y, 3.0, thumb_h);
            let _ = cr.fill();
        }
    }
    let _ = (width, height);
}

#[inline]
fn sr(c: u8) -> f64 {
    c as f64 / 255.0
}

fn rounded_rect_bottom(cr: &gtk4::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.0 {
        cr.rectangle(x, y, w, h);
        return;
    }
    let pi = std::f64::consts::PI;
    cr.new_sub_path();
    cr.move_to(x, y);
    cr.line_to(x + w, y);
    cr.line_to(x + w, y + h - r);
    cr.arc(x + w - r, y + h - r, r, 0.0, pi / 2.0);
    cr.line_to(x + r, y + h);
    cr.arc(x + r, y + h - r, r, pi / 2.0, pi);
    cr.line_to(x, y);
    cr.close_path();
}

fn is_safe_open_uri(uri: &str) -> bool {
    let lower = uri.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("mailto:")
}

fn resolve_path_candidate(
    path_part: &str,
    cwd: Option<&std::path::Path>,
) -> Option<std::path::PathBuf> {
    if path_part.is_empty() {
        return None;
    }
    let p = if let Some(rest) = path_part.strip_prefix("~/") {
        dirs::home_dir()?.join(rest)
    } else {
        let pb = std::path::PathBuf::from(path_part);
        if pb.is_absolute() {
            pb
        } else {
            cwd?.join(pb)
        }
    };
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

fn session_cwd(session: &TerminalSession) -> Option<std::path::PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let pid = session.child_process_id()?;
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = session;
        None
    }
}

fn parse_path_line_col(token: &str) -> Option<(String, Option<u32>, Option<u32>)> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    // path:line:col (common compiler/grep output). Keep path as first component.
    let parts: Vec<&str> = t.split(':').collect();
    match parts.as_slice() {
        [p] if !p.is_empty() => Some(((*p).to_string(), None, None)),
        [p, l] if !p.is_empty() => {
            if let Ok(line) = l.parse::<u32>() {
                Some(((*p).to_string(), Some(line), None))
            } else {
                Some((t.to_string(), None, None))
            }
        }
        [p, l, c, ..] if !p.is_empty() => {
            let line = l.parse::<u32>().ok();
            let col = c.parse::<u32>().ok();
            Some(((*p).to_string(), line, col))
        }
        _ => None,
    }
}

fn open_uri_or_path(target: &str, cwd: Option<&std::path::Path>) {
    let target = target.trim();
    if target.is_empty() {
        return;
    }

    // Direct URI
    if target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("file://")
        || target.starts_with("mailto:")
    {
        if !is_safe_open_uri(target) {
            return;
        }
        gtk4::show_uri(None::<&gtk4::Window>, target, gdk::CURRENT_TIME);
        return;
    }

    // Path or path:line:col
    let Some((path_part, _line, _col)) = parse_path_line_col(target) else {
        return;
    };
    let Some(resolved) = resolve_path_candidate(&path_part, cwd) else {
        return;
    };
    let resolved = std::fs::canonicalize(&resolved).unwrap_or(resolved);
    if let Ok(uri) = glib::filename_to_uri(&resolved, None) {
        if is_safe_open_uri(uri.as_str()) {
            gtk4::show_uri(None::<&gtk4::Window>, uri.as_str(), gdk::CURRENT_TIME);
        }
    }
}

fn cleaned_token(token: &str) -> &str {
    token.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | '`' | '.'
        )
    })
}

fn detect_link_target_at(
    session: &TerminalSession,
    x: f64,
    y: f64,
    metrics: &Rc<RefCell<CellMetrics>>,
) -> Option<String> {
    let m = metrics.borrow();
    if m.char_width <= 0.0 || m.line_height <= 0.0 {
        return None;
    }
    let (cols_u16, rows_u16) = session.engine.size();
    let cols = cols_u16 as usize;
    let rows = rows_u16 as usize;
    if cols == 0 || rows == 0 {
        return None;
    }
    let col = (((x - CONTENT_PADDING_X).max(0.0) / m.char_width).floor() as i32)
        .clamp(0, cols.saturating_sub(1) as i32) as usize;
    let viewport_row =
        ((y / m.line_height).floor() as i32).clamp(0, rows.saturating_sub(1) as i32) as usize;
    drop(m);

    // Prefer explicit OSC 8 hyperlink.
    if let Some(uri) = session.engine.hyperlink_at_viewport(viewport_row, col) {
        if !uri.is_empty() && is_safe_open_uri(&uri) {
            return Some(uri);
        }
    }

    let line = session.engine.viewport_line_text(viewport_row)?;
    if line.trim().is_empty() {
        return None;
    }
    let cwd = session_cwd(session);

    // Build candidate tokens, preferring token under/near click column.
    let mut candidates: Vec<String> = Vec::new();
    let mut picked: Option<String> = None;
    let mut search_from = 0usize;
    for tok in line.split_whitespace() {
        let clean = cleaned_token(tok);
        if clean.is_empty() {
            continue;
        }
        if let Some(found) = line[search_from..].find(tok) {
            let abs = search_from + found;
            let start_char = line[..abs].chars().count();
            let end_char = start_char + tok.chars().count().saturating_sub(1);
            if col >= start_char && col <= end_char + 1 {
                picked = Some(clean.to_string());
            }
            search_from = abs + tok.len();
        }
        candidates.push(clean.to_string());
    }
    if let Some(p) = picked {
        if !candidates.first().is_some_and(|c| c == &p) {
            candidates.insert(0, p);
        }
    }

    for cand in candidates {
        if cand.starts_with("http://")
            || cand.starts_with("https://")
            || cand.starts_with("file://")
            || cand.starts_with("mailto:")
        {
            if is_safe_open_uri(&cand) {
                return Some(cand);
            }
            continue;
        }
        if let Some((path_part, _, _)) = parse_path_line_col(&cand) {
            // Accept relative paths only when resolvable via session cwd.
            if resolve_path_candidate(&path_part, cwd.as_deref()).is_some() {
                return Some(cand);
            }
        }
    }
    None
}

fn pointer_cell_1based(
    _drawing_area: &DrawingArea,
    metrics: &Rc<RefCell<CellMetrics>>,
    session: &Rc<RefCell<TerminalSession>>,
    last_pointer: &Rc<Cell<Option<(f64, f64)>>>,
) -> Option<(u16, u16)> {
    if let Some((x, y)) = last_pointer.get() {
        if let Some(pos) = point_to_cell(x, y, metrics, session) {
            let s = session.borrow();
            let row_vp = pos.row + s.engine.display_offset() as i32;
            let row = (row_vp.max(0) as u16).saturating_add(1).max(1);
            let col = (pos.col as u16).saturating_add(1).max(1);
            return Some((col, row));
        }
    }
    // Fallback: cursor cell.
    let (line, col) = session.borrow().engine.cursor();
    let col1 = (col as u16).saturating_add(1).max(1);
    let row1 = if line >= 0 { (line as u16) + 1 } else { 1 };
    Some((col1, row1))
}

#[allow(clippy::too_many_arguments)]
fn encode_mouse_event(
    out: &mut Vec<u8>,
    button: u8,
    col: u16,
    row: u16,
    press: bool,
    sgr: bool,
    motion: bool,
    modifier: gtk4::gdk::ModifierType,
) {
    let mut cb = button;
    if motion {
        cb = cb.saturating_add(32);
    }
    if sgr {
        if modifier.contains(gtk4::gdk::ModifierType::SHIFT_MASK) {
            cb = cb.saturating_add(4);
        }
        if modifier.contains(gtk4::gdk::ModifierType::ALT_MASK) {
            cb = cb.saturating_add(8);
        }
        if modifier.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
            cb = cb.saturating_add(16);
        }
        // SGR: CSI < Cb ; Cx ; Cy M/m
        let suffix = if press { 'M' } else { 'm' };
        let s = format!("\x1b[<{};{};{}{}", cb, col.max(1), row.max(1), suffix);
        out.extend_from_slice(s.as_bytes());
    } else {
        // X10/normal: ESC [ M Cb Cx Cy (values offset by 32), limited range.
        // (modifier bits are not encoded here)
        let cx = (col.clamp(1, 223) as u8).saturating_add(32);
        let cy = (row.clamp(1, 223) as u8).saturating_add(32);
        let b = if press { cb.saturating_add(32) } else { 32 + 3 };
        out.extend_from_slice(&[0x1b, b'[', b'M', b, cx, cy]);
    }
}

fn keyval_to_bytes(
    keyval: gtk4::gdk::Key,
    modifier: gtk4::gdk::ModifierType,
    app_cursor: bool,
    app_keypad: bool,
) -> Vec<u8> {
    use gtk4::gdk::Key;
    let ctrl = modifier.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
    let alt = modifier.contains(gtk4::gdk::ModifierType::ALT_MASK);
    let shift = modifier.contains(gtk4::gdk::ModifierType::SHIFT_MASK);

    if ctrl {
        if let Some(ch) = keyval.to_unicode() {
            // Ctrl+Shift+C/V handled earlier for local clipboard actions.
            let code = match ch {
                '@' | ' ' => Some(0x00u8),
                'a'..='z' => Some((ch as u8) - b'a' + 1),
                'A'..='Z' => Some((ch as u8) - b'A' + 1),
                '[' => Some(0x1b),
                '\\' => Some(0x1c),
                ']' => Some(0x1d),
                '^' => Some(0x1e),
                '_' => Some(0x1f),
                '?' => Some(0x7f),
                _ => None,
            };
            if let Some(b) = code {
                return if alt { vec![0x1b, b] } else { vec![b] };
            }
        }
    }

    match keyval {
        Key::Return => b"\r".to_vec(),
        Key::KP_Enter => {
            if app_keypad {
                b"\x1bOM".to_vec()
            } else {
                b"\r".to_vec()
            }
        }
        Key::ISO_Left_Tab => b"\x1b[Z".to_vec(),
        Key::Tab => {
            if shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        Key::BackSpace => {
            if alt {
                b"\x1b\x7f".to_vec()
            } else {
                b"\x7f".to_vec()
            }
        }
        Key::Escape => b"\x1b".to_vec(),
        Key::Up => {
            if app_cursor {
                b"\x1bOA".to_vec()
            } else {
                b"\x1b[A".to_vec()
            }
        }
        Key::Down => {
            if app_cursor {
                b"\x1bOB".to_vec()
            } else {
                b"\x1b[B".to_vec()
            }
        }
        Key::Right => {
            if app_cursor {
                b"\x1bOC".to_vec()
            } else {
                b"\x1b[C".to_vec()
            }
        }
        Key::Left => {
            if app_cursor {
                b"\x1bOD".to_vec()
            } else {
                b"\x1b[D".to_vec()
            }
        }
        Key::Home => {
            if app_cursor {
                b"\x1bOH".to_vec()
            } else {
                b"\x1b[H".to_vec()
            }
        }
        Key::End => {
            if app_cursor {
                b"\x1bOF".to_vec()
            } else {
                b"\x1b[F".to_vec()
            }
        }
        Key::Page_Up => b"\x1b[5~".to_vec(),
        Key::Page_Down => b"\x1b[6~".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::KP_Up => {
            if app_keypad {
                b"\x1bOx".to_vec()
            } else if app_cursor {
                b"\x1bOA".to_vec()
            } else {
                b"\x1b[A".to_vec()
            }
        }
        Key::KP_Down => {
            if app_keypad {
                b"\x1bOr".to_vec()
            } else if app_cursor {
                b"\x1bOB".to_vec()
            } else {
                b"\x1b[B".to_vec()
            }
        }
        Key::KP_Right => {
            if app_keypad {
                b"\x1bOv".to_vec()
            } else if app_cursor {
                b"\x1bOC".to_vec()
            } else {
                b"\x1b[C".to_vec()
            }
        }
        Key::KP_Left => {
            if app_keypad {
                b"\x1bOt".to_vec()
            } else if app_cursor {
                b"\x1bOD".to_vec()
            } else {
                b"\x1b[D".to_vec()
            }
        }
        Key::KP_Home => {
            if app_keypad {
                b"\x1bOw".to_vec()
            } else if app_cursor {
                b"\x1bOH".to_vec()
            } else {
                b"\x1b[H".to_vec()
            }
        }
        Key::KP_End => {
            if app_keypad {
                b"\x1bOq".to_vec()
            } else if app_cursor {
                b"\x1bOF".to_vec()
            } else {
                b"\x1b[F".to_vec()
            }
        }
        Key::KP_Page_Up => b"\x1b[5~".to_vec(),
        Key::KP_Page_Down => b"\x1b[6~".to_vec(),
        Key::KP_Insert => b"\x1b[2~".to_vec(),
        Key::KP_Delete => b"\x1b[3~".to_vec(),
        Key::KP_Begin => {
            if app_keypad {
                b"\x1bOu".to_vec()
            } else {
                b"\x1b[E".to_vec()
            }
        }
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => b"\x1b[15~".to_vec(),
        Key::F6 => b"\x1b[17~".to_vec(),
        Key::F7 => b"\x1b[18~".to_vec(),
        Key::F8 => b"\x1b[19~".to_vec(),
        Key::F9 => b"\x1b[20~".to_vec(),
        Key::F10 => b"\x1b[21~".to_vec(),
        Key::F11 => b"\x1b[23~".to_vec(),
        Key::F12 => b"\x1b[24~".to_vec(),
        _ => {
            if let Some(ch) = keyval.to_unicode() {
                if !ch.is_control() {
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    let v = s.as_bytes().to_vec();
                    return if alt {
                        [b"\x1b".as_slice(), &v].concat()
                    } else {
                        v
                    };
                }
            }
            Vec::new()
        }
    }
}
