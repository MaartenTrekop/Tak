//! Opens the repository in Visual Studio Code.
//!
//! Through the `vscode://file/…` link that VS Code registers when it is installed,
//! so Tak starts no shell and needs no `code` on the PATH.

use super::{notice, open, CmdResult};

/// The VS Code link for a folder. Every character outside a small safe set is
/// percent-encoded, so a path cannot change what the link means.
fn vscode_url(path: &str) -> String {
    let path = path
        .strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('\\', "/");
    let path = if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    };
    let mut url = String::from("vscode://file");
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                url.push(byte as char)
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

/// Opens the root of the repository at `path` in VS Code.
#[tauri::command(async)]
pub fn open_in_vscode(app: tauri::AppHandle, path: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let repo = open(&path)?;
    let url = vscode_url(&repo.root().display().to_string());
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| notice("vscode_missing", &e.to_string()))
}

#[cfg(test)]
mod tests;
