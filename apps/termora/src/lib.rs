//! Termora core library.

pub mod config;
pub mod graphics;
#[cfg(feature = "gui")]
pub mod gui;
pub mod input;
#[cfg(unix)]
pub mod interactive;
pub mod pty;
pub mod session;
pub mod session_manager;
pub mod shell;
pub mod term_colors;
pub mod terminal;
