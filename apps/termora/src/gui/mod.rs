//! GTK4 GUI frontend.

mod window;

use anyhow::Result;
use gtk4::prelude::*;
use gtk4::Application;

const APP_ID: &str = "dev.termora.Termora";

pub fn run() -> Result<()> {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| {
        window::build_ui(app);
    });
    // Pass no args to GTK; Termora CLI args are handled before GUI launch.
    let exit_code = app.run_with_args::<&str>(&[]);
    if exit_code == glib::ExitCode::SUCCESS {
        Ok(())
    } else {
        anyhow::bail!("GTK application exited with code {:?}", exit_code)
    }
}
