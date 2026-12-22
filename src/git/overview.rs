//! Everything the main screen shows, read in one go.
//!
//! The parts do not depend on each other, so git runs for them at the same time. Starting a
//! process is slow on Windows, so what one call can answer is not asked in several.

use std::thread;

use super::{Branch, Commit, GitError, KeptFile, Operation, Repo, Result, StashEntry, Status};

/// The settings of a repository that Tak shows, from one read of git's configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    /// Remotes with their URL, in the order of the config file.
    pub remotes: Vec<(String, String)>,
    /// The account this repository is linked to.
    pub account_id: Option<String>,
    /// The identity git uses for commits here, also from the global configuration.
    pub user_name: Option<String>,
    pub user_email: Option<String>,
}

/// The state of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub status: Status,
    pub branches: Vec<Branch>,
    pub commits: Vec<Commit>,
    pub settings: Settings,
    pub operation: Option<Operation>,
    pub stashes: Vec<StashEntry>,
    pub kept: Vec<KeptFile>,
}

/// Reads `git config --list --show-scope -z`: scope, NUL, key, newline, value, NUL, and so on.
/// Later values win, like git does it.
fn parse_settings(out: &str) -> Settings {
    let mut settings = Settings::default();
    let mut fields = out.split('\0');
    while let (Some(scope), Some(entry)) = (fields.next(), fields.next()) {
        // A key without a value has no newline.
        let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
        let filled = (!value.is_empty()).then(|| value.to_string());
        match key {
            "user.name" => settings.user_name = filled,
            "user.email" => settings.user_email = filled,
            _ if scope != "local" => {}
            "tak.account" => settings.account_id = filled,
            _ => {
                if let Some(name) = key
                    .strip_prefix("remote.")
                    .and_then(|k| k.strip_suffix(".url"))
                {
                    settings.remotes.push((name.to_string(), value.to_string()));
                }
            }
        }
    }
    settings
}

/// The answer of a thread; a panic there becomes an error here.
fn joined<T>(handle: thread::ScopedJoinHandle<'_, Result<T>>) -> Result<T> {
    handle
        .join()
        .unwrap_or_else(|_| Err(GitError::Parse("reading the repository stopped".into())))
}

impl Repo {
    pub fn settings(&self) -> Result<Settings> {
        Ok(parse_settings(&self.run(&[
            "config",
            "--list",
            "--show-scope",
            "-z",
        ])?))
    }

    /// Reads the whole state, with the last `limit` commits.
    pub fn overview(&self, limit: usize) -> Result<Overview> {
        thread::scope(|scope| {
            let status = scope.spawn(|| self.status());
            let branches = scope.spawn(|| self.branches());
            let commits = scope.spawn(|| self.log(limit));
            let settings = scope.spawn(|| self.settings());
            let stashes = scope.spawn(|| self.stashes());
            let kept = scope.spawn(|| self.kept_local());
            let status = joined(status)?;
            // Only looks at files in .git; the conflicts come from the status.
            let operation = self.operation_with(&status)?;
            Ok(Overview {
                operation,
                status,
                branches: joined(branches)?,
                commits: joined(commits)?,
                settings: joined(settings)?,
                stashes: joined(stashes)?,
                kept: joined(kept)?,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_all_settings_from_one_list() {
        let out = "global\0user.name\nGlobal\0global\0user.email\ng@example.invalid\0\
                   global\0remote.wrong.url\nx\0local\0core.bare\0\
                   local\0remote.origin.url\ngit@github.com:me/app.git\0\
                   local\0remote.My.Fork.url\nhttps://example.invalid/a=b\0\
                   local\0remote.origin.fetch\n+refs/heads/*:refs/remotes/origin/*\0\
                   local\0tak.account\nwork\0local\0user.name\nLocal\0";
        assert_eq!(
            parse_settings(out),
            Settings {
                remotes: vec![
                    ("origin".into(), "git@github.com:me/app.git".into()),
                    ("My.Fork".into(), "https://example.invalid/a=b".into()),
                ],
                account_id: Some("work".into()),
                user_name: Some("Local".into()),
                user_email: Some("g@example.invalid".into()),
            }
        );
        assert_eq!(parse_settings(""), Settings::default());
    }
}
