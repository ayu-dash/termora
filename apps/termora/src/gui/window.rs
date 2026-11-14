use crate::config::{AppConfig, SessionConfig};
use crate::session::TerminalSession;
use crate::shell::quote_posix_shell_paths;
use glib::ControlFlow;
use gtk4::gdk;
use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box as GtkBox, DrawingArea, DropTarget, Orientation};
use pango::FontDescription;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy)]
struct CellMetrics {
    char_width: f64,
    line_height: f64,
}

pub fn build_ui(app: &Application) {
    let app_cfg = AppConfig::load_default_path().unwrap_or_default();
    let session_cfg = SessionConfig::from_app_config(&app_cfg);

    let session = match TerminalSession::spawn(session_cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to spawn terminal session: {e:#}");
            return;
        }
    };

    let drawing_area = DrawingArea::new();
    drawing_area.set_hexpand(true);
    drawing_area.set_vexpand(true);
    drawing_area.set_focusable(true);

    let metrics = Rc::new(RefCell::new(CellMetrics {
        char_width: 9.0,
        line_height: 18.0,
    }));
    let session_rc = Rc::new(RefCell::new(session));

    let metrics_draw = metrics.clone();
    let session_draw = session_rc.clone();
    drawing_area.set_draw_func(move |_area, cr, width, height| {
        draw_terminal(cr, width, height, &session_draw, &metrics_draw);
    });

    // Keyboard input -> PTY.
    let key_controller = gtk4::EventControllerKey::new();
    let session_key = session_rc.clone();
    key_controller.connect_key_pressed(move |_ctrl, keyval, _keycode, modifier| {
        let bytes = keyval_to_bytes(keyval, modifier);
        if bytes.is_empty() {
            return glib::Propagation::Proceed;
        }
        if let Ok(mut s) = session_key.try_borrow_mut() {
            let _ = s.write(&bytes);
        }
        glib::Propagation::Stop
    });
    drawing_area.add_controller(key_controller);

    // Poll PTY output and redraw.
    let drawing_poll = drawing_area.clone();
    let session_poll = session_rc.clone();
    glib::timeout_add_local(Duration::from_millis(16), move || {
        let mut alive = true;
        if let Ok(mut s) = session_poll.try_borrow_mut() {
            let _ = s.poll(Duration::from_millis(0));
            if s.state() != crate::session::SessionState::Running {
                // Keep UI open to show final state.
                alive = true;
            }
        }
        drawing_poll.queue_draw();
        if alive {
            ControlFlow::Continue
        } else {
            ControlFlow::Break
        }
    });

    // Resize PTY when drawing area size changes.
    let session_resize = session_rc.clone();
    let metrics_resize = metrics.clone();
    drawing_area.connect_resize(move |_area, width, height| {
        let (cw, lh) = {
            let m = metrics_resize.borrow();
            (m.char_width.max(1.0), m.line_height.max(1.0))
        };
        let cols = ((width as f64) / cw).floor().max(2.0) as u16;
        let rows = ((height as f64) / lh).floor().max(2.0) as u16;
        if let Ok(mut s) = session_resize.try_borrow_mut() {
            let (cur_c, cur_r) = s.engine.size();
            if cur_c != cols || cur_r != rows {
                let _ = s.resize(cols, rows);
            }
        }
    });

    // Drag and drop: insert file paths as safely quoted text (no execution).
    // Accept text/uri-list payloads (common for file managers, including folders).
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
        eprintln!("termora: inserting {} dropped path(s)", paths.len());
        insert_paths(&session_drop_text, &paths);
        true
    });
    drawing_area.add_controller(drop_text);

    let container = GtkBox::new(Orientation::Vertical, 0);
    container.append(&drawing_area);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Termora")
        .default_width(900)
        .default_height(600)
        .child(&container)
        .build();

    window.present();
    drawing_area.grab_focus();
}

fn insert_paths(session: &Rc<RefCell<TerminalSession>>, paths: &[String]) {
    let quoted = quote_posix_shell_paths(paths.iter().map(|s| s.as_str()));
    if let Ok(mut s) = session.try_borrow_mut() {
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
                // Some file managers provide plain absolute paths as text.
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

fn draw_terminal(
    cr: &gtk4::cairo::Context,
    width: i32,
    height: i32,
    session: &Rc<RefCell<TerminalSession>>,
    metrics: &Rc<RefCell<CellMetrics>>,
) {
    // Background
    cr.set_source_rgb(0.07, 0.07, 0.09);
    cr.rectangle(0.0, 0.0, width as f64, height as f64);
    let _ = cr.fill();

    let layout = pangocairo::functions::create_layout(cr);
    let font_desc = FontDescription::from_string("Monospace 11");
    layout.set_font_description(Some(&font_desc));

    // Update metrics from font.
    layout.set_text("M");
    let (mw, mh) = layout.pixel_size();
    if mw > 0 && mh > 0 {
        let mut m = metrics.borrow_mut();
        m.char_width = mw as f64;
        m.line_height = mh as f64;
    }

    let s = match session.try_borrow() {
        Ok(s) => s,
        Err(_) => return,
    };
    let (cols, rows) = s.engine.size();
    let (m_w, m_h) = {
        let m = metrics.borrow();
        (m.char_width, m.line_height)
    };

    cr.set_source_rgb(0.92, 0.92, 0.92);
    for r in 0..rows as usize {
        if let Some(line) = s.engine.viewport_line_text(r) {
            if line.is_empty() {
                continue;
            }
            layout.set_text(&line);
            let y = r as f64 * m_h;
            cr.move_to(0.0, y);
            pangocairo::functions::show_layout(cr, &layout);
        }
    }

    // Cursor (block outline) when not scrolled back.
    if s.engine.display_offset() == 0 {
        let (cur_line, cur_col) = s.engine.cursor();
        if cur_line >= 0 && (cur_line as usize) < rows as usize && cur_col < cols as usize {
            let x = cur_col as f64 * m_w;
            let y = cur_line as f64 * m_h;
            cr.set_source_rgba(0.9, 0.9, 0.9, 0.7);
            cr.rectangle(x, y, m_w.max(2.0), m_h.max(2.0));
            let _ = cr.stroke();
        }
    }
    let _ = (cols, width, height);
}

fn keyval_to_bytes(keyval: gtk4::gdk::Key, modifier: gtk4::gdk::ModifierType) -> Vec<u8> {
    use gtk4::gdk::Key;
    let ctrl = modifier.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
    let alt = modifier.contains(gtk4::gdk::ModifierType::ALT_MASK);

    if ctrl {
        if let Some(ch) = keyval.to_unicode() {
            let code = match ch {
                '@' | ' ' => Some(0x00u8),
                'a'..='z' => Some((ch as u8) - b'a' + 1),
                'A'..='Z' => Some((ch as u8) - b'A' + 1),
                '[' => Some(0x1b),
                '\\' => Some(0x1c),
                ']' => Some(0x1d),
                '^' => Some(0x1e),
                '_' => Some(0x1f),
                _ => None,
            };
            if let Some(b) = code {
                return if alt { vec![0x1b, b] } else { vec![b] };
            }
        }
    }

    match keyval {
        Key::Return | Key::KP_Enter => b"\r".to_vec(),
        Key::Tab | Key::ISO_Left_Tab => b"\t".to_vec(),
        Key::BackSpace => b"\x7f".to_vec(),
        Key::Escape => b"\x1b".to_vec(),
        Key::Up => b"\x1b[A".to_vec(),
        Key::Down => b"\x1b[B".to_vec(),
        Key::Right => b"\x1b[C".to_vec(),
        Key::Left => b"\x1b[D".to_vec(),
        Key::Home => b"\x1b[H".to_vec(),
        Key::End => b"\x1b[F".to_vec(),
        Key::Page_Up => b"\x1b[5~".to_vec(),
        Key::Page_Down => b"\x1b[6~".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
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
