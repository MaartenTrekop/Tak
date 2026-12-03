//! Cloning, with validation of the address and the directory name.

use std::path::Path;

use super::run::run_in_env;
use super::{GitError, Refusal, Repo, Result};

/// Clones `url` into directory `name` in `parent` and opens the result.
/// `config` holds extra settings for the clone itself, such as `core.sshCommand=…`.
/// Only https and ssh addresses; the directory name is one simple word and must not exist yet.
pub fn clone(url: &str, parent: &Path, name: &str, config: &[String]) -> Result<Repo> {
    clone_with_env(url, parent, name, config, &[])
}

/// Like `clone`, with extra environment variables for git. These stay out of the
/// process list, which makes them the place for an authorization header
/// (`GIT_CONFIG_COUNT`/`GIT_CONFIG_KEY_0`/`GIT_CONFIG_VALUE_0`). They apply to the
/// clone only and are not written to the new repository.
pub fn clone_with_env(
    url: &str,
    parent: &Path,
    name: &str,
    config: &[String],
    env: &[(&str, &str)],
) -> Result<Repo> {
    if !clone_url_allowed(url) {
        return Err(GitError::Refused(Refusal::CloneUrl));
    }
    clone_to(url, parent, name, config, env)
}

pub(super) fn clone_url_allowed(url: &str) -> bool {
    if url.starts_with('-') || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if url.starts_with("https://") || url.starts_with("ssh://") {
        return true;
    }
    // scp form: user@host:path (no scheme, with an @ before the colon)
    match url.split_once(':') {
        Some((left, path)) => left.contains('@') && !left.contains('/') && !path.is_empty(),
        None => false,
    }
}

/// A directory name that works on every system: letters, digits, dot, dash and underscore,
/// not starting with a dot or dash and not ending with a dot.
fn clone_name_allowed(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with(['.', '-'])
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn clone_to(
    url: &str,
    parent: &Path,
    name: &str,
    config: &[String],
    env: &[(&str, &str)],
) -> Result<Repo> {
    if !clone_name_allowed(name) {
        return Err(GitError::Refused(Refusal::CloneName(name.to_string())));
    }
    let target = parent.join(name);
    if target.exists() {
        return Err(GitError::Refused(Refusal::CloneTarget(
            target.display().to_string(),
        )));
    }
    let mut args: Vec<&str> = Vec::new();
    for setting in config {
        args.push("-c");
        args.push(setting);
    }
    args.extend(["clone", "--quiet", "--", url, name]);
    run_in_env(parent, &args, env)?;
    Repo::open(&target)
}

#[cfg(test)]
mod tests;
