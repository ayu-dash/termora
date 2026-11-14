//! Termora core library (early foundation).

pub mod config;
#[cfg(unix)]
pub mod interactive;
pub mod pty;
pub mod session;
pub mod shell;
pub mod terminal;
