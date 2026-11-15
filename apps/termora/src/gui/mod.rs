//! GTK4 GUI frontend.

mod window;

use crate::config::AppConfig;
use anyhow::Result;
use gtk4::prelude::*;
use gtk4::Application;
use std::rc::Rc;

const APP_ID: &str = "dev.termora.Termora";

pub fn run(app_cfg: AppConfig) -> Result<()> {
    let app = Application::builder().application_id(APP_ID).build();
    let app_cfg = Rc::new(app_cfg);
    app.connect_activate(move |app| {
        window::build_ui(app, (*app_cfg).clone());
    });
    // Pass no args to GTK; Termora CLI args are handled before GUI launch.
    let exit_code = app.run_with_args::<&str>(&[]);
    if exit_code == glib::ExitCode::SUCCESS {
        Ok(())
    } else {
        anyhow::bail!("GTK application exited with code {:?}", exit_code)
    }
}
