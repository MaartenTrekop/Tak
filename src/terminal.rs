//! A program in a pseudo terminal, for the built-in terminal of the window.
//!
//! lazygit (or a shell) runs here as if it were in a real terminal window.
//! This module knows nothing about the UI: it delivers the output as bytes and accepts
//! keystrokes as bytes.

use std::fmt;
use std::io::{Read, Write};
use std::path::Path;

use portable_pty::{native_pty_system, Child, ChildKiller, CommandBuilder, MasterPty, PtySize};

#[derive(Debug)]
pub enum TerminalError {
    /// The pseudo terminal could not be created.
    Pty(String),
    /// The program could not be started, usually because it is not installed.
    Spawn { program: String, reason: String },
    /// Writing to or resizing the terminal failed.
    Io(String),
}

impl TerminalError {
    pub fn code(&self) -> &'static str {
        match self {
            TerminalError::Pty(_) => "terminal_pty",
            TerminalError::Spawn { .. } => "terminal_spawn",
            TerminalError::Io(_) => "terminal_io",
        }
    }

    pub fn arg(&self) -> Option<String> {
        match self {
            TerminalError::Spawn { program, .. } => Some(program.clone()),
            _ => None,
        }
    }
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TerminalError::Pty(e) => write!(f, "could not create a terminal: {e}"),
            TerminalError::Spawn { program, reason } => {
                write!(f, "could not start {program}: {reason}")
            }
            TerminalError::Io(e) => write!(f, "terminal error: {e}"),
        }
    }
}

impl std::error::Error for TerminalError {}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.max(2),
        cols: cols.max(2),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// The system's default shell.
pub fn default_shell() -> String {
    if cfg!(windows) {
        "powershell.exe".to_string()
    } else {
        std::env::var("SHELL")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/bin/sh".to_string())
    }
}

/// The side of the terminal the UI talks to: writing, resizing and stopping.
pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

/// A started program: the control side, the output to read and the process to wait for.
pub struct Session {
    pub terminal: Terminal,
    pub output: Box<dyn Read + Send>,
    pub child: Box<dyn Child + Send + Sync>,
}

/// Starts `program` in a pseudo terminal, in directory `dir`.
pub fn spawn(
    program: &str,
    args: &[&str],
    dir: &Path,
    cols: u16,
    rows: u16,
) -> Result<Session, TerminalError> {
    let pair = native_pty_system()
        .openpty(size(cols, rows))
        .map_err(|e| TerminalError::Pty(e.to_string()))?;
    let mut command = CommandBuilder::new(program);
    command.args(args);
    command.cwd(dir);
    // Programs like lazygit look at this to pick the right colours and keys.
    command.env("TERM", "xterm-256color");
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| TerminalError::Spawn {
            program: program.to_string(),
            reason: e.to_string(),
        })?;
    // The child's side of the terminal is no longer needed; keeping it open would hide the end of the output.
    drop(pair.slave);
    let output = pair
        .master
        .try_clone_reader()
        .map_err(|e| TerminalError::Pty(e.to_string()))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| TerminalError::Pty(e.to_string()))?;
    let killer = child.clone_killer();
    Ok(Session {
        terminal: Terminal {
            master: pair.master,
            writer,
            killer,
        },
        output,
        child,
    })
}

impl Terminal {
    /// Sends keystrokes to the program.
    pub fn write(&mut self, data: &[u8]) -> Result<(), TerminalError> {
        self.writer
            .write_all(data)
            .and_then(|()| self.writer.flush())
            .map_err(|e| TerminalError::Io(e.to_string()))
    }

    /// Resizes, so the program re-lays out its screen.
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), TerminalError> {
        self.master
            .resize(size(cols, rows))
            .map_err(|e| TerminalError::Io(e.to_string()))
    }

    /// Stops the program. A program that already stopped is not an error.
    pub fn kill(&mut self) {
        let _ = self.killer.kill();
    }
}

#[cfg(test)]
mod tests;
