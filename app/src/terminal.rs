//! The terminals (lazygit and a shell) in the window.

use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use base64::Engine;
use serde::Serialize;
use tak::terminal::{default_shell, spawn, Terminal};
use tauri::{Emitter, Manager};

use super::{notice, open, CmdResult};

/// The open terminals of the window.
#[derive(Default)]
pub(crate) struct Terminals {
    next: AtomicU32,
    open: Mutex<HashMap<u32, Terminal>>,
}

impl Terminals {
    fn with<T>(&self, id: u32, f: impl FnOnce(&mut Terminal) -> T) -> Option<T> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        open.get_mut(&id).map(f)
    }

    fn remove(&self, id: u32) -> Option<Terminal> {
        self.open
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id)
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct TermData {
    id: u32,
    /// The output as base64, because a chunk can end in the middle of a character.
    data: String,
}

#[derive(Clone, Serialize)]
pub(crate) struct TermExit {
    id: u32,
}

/// Starts lazygit or a shell in the repository directory and returns the terminal number.
/// The output arrives as event `term-data`; the end as `term-exit`.
#[tauri::command(async)]
pub fn term_open(
    app: tauri::AppHandle,
    path: String,
    program: String,
    cols: u16,
    rows: u16,
) -> CmdResult<u32> {
    let repo = open(&path)?;
    let program = match program.as_str() {
        "lazygit" => "lazygit".to_string(),
        "shell" => default_shell(),
        _ => return Err(notice("unknown_program", "unknown terminal program")),
    };
    let session = spawn(&program, &[], repo.root(), cols, rows)?;
    let terminals = app.state::<Terminals>();
    let id = terminals.next.fetch_add(1, Ordering::Relaxed) + 1;
    terminals
        .open
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, session.terminal);

    let mut output = session.output;
    let reader = app.clone();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        while let Ok(n) = output.read(&mut buffer) {
            if n == 0 {
                break;
            }
            let data = base64::engine::general_purpose::STANDARD.encode(&buffer[..n]);
            let _ = reader.emit("term-data", TermData { id, data });
        }
    });

    let mut child = session.child;
    std::thread::spawn(move || {
        let _ = child.wait();
        // Wait a moment so the last output still gets read; then close the
        // terminal, which also stops the reading.
        std::thread::sleep(std::time::Duration::from_millis(200));
        app.state::<Terminals>().remove(id);
        let _ = app.emit("term-exit", TermExit { id });
    });
    Ok(id)
}

#[tauri::command(async)]
pub fn term_write(app: tauri::AppHandle, id: u32, data: String) -> CmdResult<()> {
    match app
        .state::<Terminals>()
        .with(id, |t| t.write(data.as_bytes()))
    {
        Some(result) => Ok(result?),
        None => Ok(()),
    }
}

#[tauri::command(async)]
pub fn term_resize(app: tauri::AppHandle, id: u32, cols: u16, rows: u16) -> CmdResult<()> {
    match app.state::<Terminals>().with(id, |t| t.resize(cols, rows)) {
        Some(result) => Ok(result?),
        None => Ok(()),
    }
}

#[tauri::command(async)]
pub fn term_close(app: tauri::AppHandle, id: u32) {
    if let Some(mut terminal) = app.state::<Terminals>().remove(id) {
        terminal.kill();
    }
}
