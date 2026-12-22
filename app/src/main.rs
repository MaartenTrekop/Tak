//! Tak with a window. This layer is deliberately thin: every command calls the
//! `tak` library and converts the result into data for the UI.

// No console window next to the program in a release build on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use tak::accounts::{AccountError, AccountStore, Warning};
use tak::git::{GitError, LineKind, Repo};
use tak::rules::RuleError;
use tak::terminal::TerminalError;

mod accounts;
mod azure;
mod cleanup;
mod clone;
mod editor;
mod inspect;
mod manage;
mod pipelines;
mod progress;
mod quit;
mod repo;
mod rules;
mod terminal;

/// Number of commits the history loads at once.
const HISTORY_LIMIT: usize = 300;

/// An error or warning for the UI: a fixed code to translate,
/// the English text as a fallback and the variable part of the message.
#[derive(Clone, Debug, Serialize)]
struct Notice {
    code: String,
    message: String,
    arg: Option<String>,
}

fn notice(code: &str, message: &str) -> Notice {
    Notice {
        code: code.to_string(),
        message: message.to_string(),
        arg: None,
    }
}

impl From<GitError> for Notice {
    fn from(e: GitError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<AccountError> for Notice {
    fn from(e: AccountError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<RuleError> for Notice {
    fn from(e: RuleError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<TerminalError> for Notice {
    fn from(e: TerminalError) -> Self {
        Notice {
            code: e.code().to_string(),
            message: e.to_string(),
            arg: e.arg(),
        }
    }
}

impl From<&Warning> for Notice {
    fn from(w: &Warning) -> Self {
        Notice {
            code: w.code().to_string(),
            message: w.to_string(),
            arg: Some(w.arg()),
        }
    }
}

fn filled(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

type CmdResult<T> = Result<T, Notice>;

fn open(path: &str) -> CmdResult<Repo> {
    Ok(Repo::open(path)?)
}

fn store() -> CmdResult<AccountStore> {
    AccountStore::default_path()
        .map(AccountStore::at)
        .ok_or_else(|| {
            notice(
                "no_config_dir",
                "no configuration folder found for the accounts",
            )
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CommitDto {
    id: String,
    short_id: String,
    author: String,
    time: i64,
    branches: Vec<String>,
    tags: Vec<String>,
    is_head: bool,
    subject: String,
    lane: usize,
    joins: Vec<usize>,
    through: Vec<usize>,
    parent_lanes: Vec<usize>,
}

#[derive(Serialize)]
struct DiffLineDto {
    /// "hunk", "added", "removed" or "context"
    kind: &'static str,
    text: String,
}

#[derive(Serialize)]
struct DiffDto {
    lines: Vec<DiffLineDto>,
    added: u32,
    removed: u32,
    binary: bool,
    truncated: bool,
}

fn diff_dto(diff: tak::git::FileDiff) -> DiffDto {
    DiffDto {
        lines: diff
            .lines
            .into_iter()
            .map(|l| DiffLineDto {
                kind: match l.kind {
                    LineKind::Hunk => "hunk",
                    LineKind::Added => "added",
                    LineKind::Removed => "removed",
                    LineKind::Context => "context",
                },
                text: l.text,
            })
            .collect(),
        added: diff.added,
        removed: diff.removed,
        binary: diff.binary,
        truncated: diff.truncated,
    }
}

/// An app started from the Finder or the Dock gets a short PATH, without the folders where
/// Homebrew installs programs. git itself is found, but not what it may call, such as
/// git-lfs, gpg or a credential helper.
#[cfg(target_os = "macos")]
fn add_homebrew_to_path() {
    let path = std::env::var("PATH").unwrap_or_default();
    let mut parts: Vec<&str> = path.split(':').filter(|p| !p.is_empty()).collect();
    for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
        if !parts.contains(&dir) {
            parts.push(dir);
        }
    }
    std::env::set_var("PATH", parts.join(":"));
}

fn main() {
    // Before anything else starts a thread.
    #[cfg(target_os = "macos")]
    add_homebrew_to_path();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(terminal::Terminals::default())
        .manage(pipelines::Clients::default())
        .manage(quit::QuitGuard::default())
        .setup(|_app| {
            // Windows asks every window before signing out or shutting down.
            #[cfg(windows)]
            if let Some(window) = tauri::Manager::get_webview_window(&*_app, "main") {
                quit::session::watch(&window);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if quit::hold(tauri::Manager::app_handle(window)) {
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            repo::snapshot,
            repo::open_repo,
            repo::pick_folder,
            repo::stage,
            repo::unstage,
            repo::stage_all,
            repo::unstage_all,
            repo::commit,
            repo::fetch,
            repo::pull,
            repo::push,
            repo::switch_branch,
            repo::changes,
            repo::open_new_pr,
            accounts::use_account,
            accounts::repo_account,
            repo::scan_repos,
            accounts::list_accounts,
            accounts::save_account,
            accounts::remove_account,
            terminal::term_open,
            terminal::term_write,
            terminal::term_resize,
            terminal::term_close,
            repo::file_diff,
            rules::rules_list,
            rules::rule_save,
            rules::rule_remove,
            rules::rule_run,
            rules::branch_update,
            pipelines::pipelines_info,
            pipelines::pipelines_token_save,
            pipelines::pipelines_token_remove,
            pipelines::pipelines_runs,
            pipelines::pipelines_jobs,
            pipelines::pipelines_log,
            pipelines::pipelines_workflows,
            pipelines::pipelines_inputs,
            pipelines::pipelines_dispatch,
            pipelines::pipelines_rerun,
            pipelines::pipelines_cancel,
            pipelines::open_github,
            editor::open_in_vscode,
            pipelines::account_has_token,
            pipelines::account_repos,
            pipelines::clone_repo,
            clone::clone_from_url,
            azure::azure_info,
            azure::azure_connect,
            azure::azure_disconnect,
            azure::azure_repos,
            azure::azure_clone,
            azure::azure_pull_requests,
            azure::open_azure,
            inspect::commit_details,
            inspect::commit_diff,
            inspect::history_search,
            inspect::file_history,
            inspect::blame,
            manage::branch_create,
            manage::branch_publish,
            manage::branch_rename,
            manage::branch_delete_check,
            manage::branch_delete,
            manage::remote_branch_delete,
            manage::remotes_list,
            manage::remote_add,
            manage::remote_set_url,
            manage::remote_rename,
            manage::remote_remove,
            manage::push_state,
            manage::push_force,
            manage::last_commit,
            manage::amend,
            manage::stash_push,
            manage::stash_pop,
            manage::stash_drop,
            manage::keep_local,
            manage::stop_keeping_local,
            manage::kept_copy_show,
            manage::kept_copy_drop,
            manage::discard,
            manage::discard_all,
            manage::diff_view,
            manage::stage_lines,
            manage::unstage_lines,
            manage::discard_lines,
            manage::reset_check,
            manage::reset,
            manage::pick_check,
            cleanup::cleanup_default,
            cleanup::cleanup_info,
            cleanup::cleanup_preview,
            cleanup::cleanup_apply,
            cleanup::cleanup_undo,
            cleanup::commit_fixup,
            manage::cherry_pick,
            manage::revert,
            manage::merge_check,
            manage::merge,
            manage::rebase,
            manage::op_continue,
            manage::op_abort,
            manage::conflict_file,
            manage::resolve_blocks,
            manage::resolve_text,
            manage::resolve_side,
            manage::repo_remove_check,
            manage::repo_trash,
            quit::quit_guard,
            quit::quit_cancel,
            quit::quit_now
        ])
        .build(tauri::generate_context!())
        .expect("Tak could not start")
        .run(|app, event| {
            // Quitting the whole program (Cmd+Q on macOS). Tak's own exit has a code.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                if quit::hold(app) {
                    api.prevent_exit();
                }
            }
        });
}
