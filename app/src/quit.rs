//! Warning before Tak closes while the open repository has work that exists only on this
//! computer: local changes, or commits that are on no remote. It covers closing the window
//! (and Cmd+Q on macOS) and, on Windows, signing out and shutting down.
//!
//! The UI tells this module which repository to watch (`quit_guard`); `None` means the
//! warning is off in Settings or no repository is open. Nothing is ever changed here: the
//! check only reads, and the choice to close anyway or keep working stays with the user.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// How long the check may take while Windows waits for an answer.
#[cfg_attr(not(windows), allow(dead_code))]
const SESSION_WAIT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(crate) struct QuitGuard {
    /// The repository to check, and whether the UI is in Dutch.
    watch: Mutex<Option<(String, bool)>>,
    /// The user chose to close anyway: from now on nothing holds Tak back.
    leaving: AtomicBool,
    /// The UI was asked and has not answered "Keep Tak open" yet. Closing again then
    /// closes for real, so Tak can never get stuck if the question does not appear.
    asked: AtomicBool,
}

impl QuitGuard {
    fn watched(&self) -> Option<(String, bool)> {
        if self.leaving.load(Ordering::SeqCst) {
            return None;
        }
        self.watch.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Unpushed {
    branch: String,
    count: u32,
}

/// What would only remain on this computer. Sent to the UI as event `quit-requested`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pending {
    path: String,
    changes: usize,
    unpushed: Vec<Unpushed>,
    /// Windows is signing out or shutting down (rather than the window being closed).
    session: bool,
}

/// Reads what exists only here. `None` if there is nothing, or if the repository can no
/// longer be read (then there is nothing Tak can protect either).
fn check(path: &str) -> Option<Pending> {
    let c = tak::git::Repo::open(path).ok()?.remove_check().ok()?;
    if c.changes == 0 && c.unpushed.is_empty() {
        return None;
    }
    Some(Pending {
        path: path.to_string(),
        changes: c.changes,
        unpushed: c
            .unpushed
            .into_iter()
            .map(|(branch, count)| Unpushed { branch, count })
            .collect(),
        session: false,
    })
}

/// The UI sets which repository to watch; `None` switches the warning off.
#[tauri::command]
pub fn quit_guard(state: tauri::State<'_, QuitGuard>, path: Option<String>, dutch: bool) {
    *state.watch.lock().unwrap_or_else(|e| e.into_inner()) = path.map(|p| (p, dutch));
}

/// The user chose "Keep Tak open": the next close asks again.
#[tauri::command]
pub fn quit_cancel(state: tauri::State<'_, QuitGuard>) {
    state.asked.store(false, Ordering::SeqCst);
}

/// The user chose "Close anyway".
#[tauri::command]
pub fn quit_now(app: AppHandle, state: tauri::State<'_, QuitGuard>) {
    state.leaving.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// Brings the window to the front, so the question is seen.
fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Closing was requested. Returns true if Tak must stay open for now: then the check runs
/// in the background and either closes Tak or asks the UI.
pub(crate) fn hold<R: Runtime>(app: &AppHandle<R>) -> bool {
    let guard = app.state::<QuitGuard>();
    let Some((path, _)) = guard.watched() else {
        return false;
    };
    if guard.asked.load(Ordering::SeqCst) {
        guard.leaving.store(true, Ordering::SeqCst);
        return false;
    }
    let app = app.clone();
    std::thread::spawn(move || match check(&path) {
        None => {
            app.state::<QuitGuard>()
                .leaving
                .store(true, Ordering::SeqCst);
            app.exit(0);
        }
        Some(pending) => {
            app.state::<QuitGuard>().asked.store(true, Ordering::SeqCst);
            show(&app);
            let _ = app.emit("quit-requested", pending);
        }
    });
    true
}

/// Windows asks whether it may sign out or shut down. Returns the reason Windows shows
/// for Tak in its list, or `None` if Tak can go. The answer has to come quickly, so a
/// check that takes too long counts as "there may be work".
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn session_reason<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    let (path, dutch) = app.state::<QuitGuard>().watched()?;
    let (tx, rx) = mpsc::channel();
    let p = path.clone();
    std::thread::spawn(move || {
        let _ = tx.send(check(&p));
    });
    match rx.recv_timeout(SESSION_WAIT) {
        Ok(None) => None,
        Ok(Some(pending)) => {
            let reason = reason(&pending, dutch);
            show(app);
            let _ = app.emit(
                "quit-requested",
                Pending {
                    session: true,
                    ..pending
                },
            );
            Some(reason)
        }
        Err(_) => Some(if dutch {
            "Tak controleert nog of er werk niet gepusht is.".to_string()
        } else {
            "Tak is still checking for work that is not pushed.".to_string()
        }),
    }
}

/// One short sentence for the Windows sign-out screen.
fn reason(p: &Pending, dutch: bool) -> String {
    let commits: u32 = p.unpushed.iter().map(|u| u.count).sum();
    let mut parts = Vec::new();
    if commits > 0 {
        let branches = p
            .unpushed
            .iter()
            .map(|u| u.branch.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(match (dutch, commits) {
            (false, 1) => format!("1 commit not pushed ({branches})"),
            (false, n) => format!("{n} commits not pushed ({branches})"),
            (true, 1) => format!("1 commit niet gepusht ({branches})"),
            (true, n) => format!("{n} commits niet gepusht ({branches})"),
        });
    }
    if p.changes > 0 {
        parts.push(match (dutch, p.changes) {
            (false, 1) => "1 file with local changes".to_string(),
            (false, n) => format!("{n} files with local changes"),
            (true, 1) => "1 bestand met lokale wijzigingen".to_string(),
            (true, n) => format!("{n} bestanden met lokale wijzigingen"),
        });
    }
    let name = std::path::Path::new(&p.path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.path.clone());
    format!(
        "{name}: {}.",
        parts.join(if dutch { " en " } else { " and " })
    )
}

/// Windows: answer WM_QUERYENDSESSION for the main window.
#[cfg(windows)]
pub(crate) mod session {
    use std::sync::OnceLock;

    use tauri::{AppHandle, Manager, WebviewWindow};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Shutdown::{
        ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};

    static APP: OnceLock<AppHandle> = OnceLock::new();
    const SUBCLASS_ID: usize = 0x7a6b;

    /// Starts listening on the main window.
    pub(crate) fn watch(window: &WebviewWindow) {
        let Ok(hwnd) = window.hwnd() else {
            return;
        };
        let _ = APP.set(window.app_handle().clone());
        // SAFETY: the handle belongs to a live window of this thread; the procedure only
        // uses the static app handle.
        unsafe {
            SetWindowSubclass(hwnd.0, Some(procedure), SUBCLASS_ID, 0);
        }
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        match msg {
            WM_QUERYENDSESSION => {
                if let Some(reason) = APP.get().and_then(super::session_reason) {
                    let wide: Vec<u16> = reason.encode_utf16().chain(Some(0)).collect();
                    ShutdownBlockReasonCreate(hwnd, wide.as_ptr());
                    // FALSE: Windows shows Tak with the reason, and the user chooses.
                    return 0;
                }
                ShutdownBlockReasonDestroy(hwnd);
            }
            WM_ENDSESSION => {
                ShutdownBlockReasonDestroy(hwnd);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(changes: usize, unpushed: &[(&str, u32)]) -> Pending {
        Pending {
            path: "/work/customer-portal".into(),
            changes,
            unpushed: unpushed
                .iter()
                .map(|(b, n)| Unpushed {
                    branch: b.to_string(),
                    count: *n,
                })
                .collect(),
            session: false,
        }
    }

    #[test]
    fn reason_names_commits_branches_and_changes() {
        assert_eq!(
            reason(&pending(3, &[("feature/x", 2), ("main", 1)]), false),
            "customer-portal: 3 commits not pushed (feature/x, main) and 3 files with local changes."
        );
        assert_eq!(
            reason(&pending(0, &[("feature/x", 1)]), true),
            "customer-portal: 1 commit niet gepusht (feature/x)."
        );
        assert_eq!(
            reason(&pending(1, &[]), true),
            "customer-portal: 1 bestand met lokale wijzigingen."
        );
    }

    fn git(dir: &std::path::Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "T")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "T")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    /// Against a real repository with a remote: clean, then a change, then a commit that
    /// is not pushed, then pushed again.
    #[test]
    fn check_sees_changes_and_unpushed_commits() {
        let base = std::env::temp_dir().join(format!("tak-quit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let remote = base.join("remote.git");
        let work = base.join("work");
        std::fs::create_dir_all(&remote).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        git(&remote, &["init", "--quiet", "--bare", "-b", "main"]);
        git(&work, &["init", "--quiet", "-b", "main"]);
        git(
            &work,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        std::fs::write(work.join("a.txt"), "a").unwrap();
        git(&work, &["add", "a.txt"]);
        git(&work, &["commit", "--quiet", "-m", "first"]);
        git(&work, &["push", "--quiet", "-u", "origin", "main"]);
        let path = work.to_str().unwrap();

        assert_eq!(check(path), None, "everything pushed and clean");

        std::fs::write(work.join("a.txt"), "b").unwrap();
        let p = check(path).expect("a local change");
        assert_eq!((p.changes, p.unpushed.len()), (1, 0));

        git(&work, &["commit", "--quiet", "-am", "second"]);
        let p = check(path).expect("a commit that is not pushed");
        assert_eq!(p.changes, 0);
        assert_eq!(
            p.unpushed,
            vec![Unpushed {
                branch: "main".into(),
                count: 1
            }]
        );

        git(&work, &["push", "--quiet"]);
        assert_eq!(check(path), None, "pushed again");

        assert_eq!(check(base.join("gone").to_str().unwrap()), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
