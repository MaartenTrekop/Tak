//! Klonen, met controle van het adres en de mapnaam.

use std::path::Path;

use super::run::run_in;
use super::{GitError, Refusal, Repo, Result};

/// Kloont `url` naar de map `name` in `parent` en opent het resultaat.
/// `config` zijn extra instellingen voor het klonen zelf, zoals `core.sshCommand=…`.
/// Alleen https- en ssh-adressen; de mapnaam is één eenvoudig woord en mag nog niet bestaan.
pub fn clone(url: &str, parent: &Path, name: &str, config: &[String]) -> Result<Repo> {
    if !clone_url_allowed(url) {
        return Err(GitError::Refused(Refusal::CloneUrl));
    }
    clone_to(url, parent, name, config)
}

pub(super) fn clone_url_allowed(url: &str) -> bool {
    if url.starts_with('-') || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if url.starts_with("https://") || url.starts_with("ssh://") {
        return true;
    }
    // scp-vorm: gebruiker@host:pad (zonder schema, met een @ vóór de dubbele punt)
    match url.split_once(':') {
        Some((left, path)) => left.contains('@') && !left.contains('/') && !path.is_empty(),
        None => false,
    }
}

/// Een mapnaam die op elk systeem werkt: letters, cijfers, punt, streepje en liggend streepje,
/// niet beginnend met een punt of streepje en niet eindigend op een punt.
fn clone_name_allowed(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with(['.', '-'])
        && !name.ends_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn clone_to(url: &str, parent: &Path, name: &str, config: &[String]) -> Result<Repo> {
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
    run_in(parent, &args)?;
    Repo::open(&target)
}

#[cfg(test)]
mod tests;
