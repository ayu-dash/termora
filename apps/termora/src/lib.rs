//! Termora core library (early foundation).

pub mod config;
pub mod input;
#[cfg(unix)]
pub mod interactive;
pub mod pty;
pub mod session;
pub mod session_manager;
pub mod shell;
pub mod terminal;
