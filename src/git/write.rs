//! Acties die iets veranderen: ophalen, pullen, pushen, stagen, committen en wisselen van branch.
//!
//! Uitgangspunten:
//! - nooit force-pushen;
//! - pullen is alleen fast-forward, bij uiteenlopende historie verandert er niets;
//! - bestandsnamen gaan letterlijk naar git, zonder jokertekens.

use super::{BranchKind, GitError, Repo, Result};

/// Wat een pull heeft gedaan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PullOutcome {
    /// Er was niets nieuws op de upstream.
    UpToDate,
    /// De branch is vooruitgezet met dit aantal commits.
    FastForwarded { commits: u32 },
    /// Lokaal en remote zijn uit elkaar gegroeid. Er is niets gewijzigd;
    /// de gebruiker kiest zelf tussen rebasen en mergen.
    Diverged { ahead: u32, behind: u32 },
}

fn refused(msg: &str) -> GitError {
    GitError::Refused(msg.to_string())
}

/// Bouwt `git --literal-pathspecs <commando> -- <paden>`: elk pad is precies één bestand,
/// ook als de naam een sterretje of een dubbele punt bevat.
fn with_paths<'a>(command: &[&'a str], paths: &'a [&'a str]) -> Vec<&'a str> {
    let mut args = vec!["--literal-pathspecs"];
    args.extend_from_slice(command);
    args.push("--");
    args.extend_from_slice(paths);
    args
}

impl Repo {
    fn default_remote(&self) -> Result<String> {
        let remotes = self.remote_urls()?;
        remotes
            .iter()
            .find(|(name, _)| name == "origin")
            .or_else(|| remotes.first())
            .map(|(name, _)| name.clone())
            .ok_or_else(|| refused("deze repository heeft geen remote"))
    }

    /// Haalt alle remotes op en ruimt verwijzingen naar verwijderde remote branches op.
    /// Verandert geen lokale branch en raakt de werkmap niet aan.
    pub fn fetch(&self) -> Result<()> {
        self.default_remote()?;
        self.run(&["fetch", "--all", "--prune", "--quiet"])?;
        Ok(())
    }

    /// Haalt op en zet de huidige branch vooruit als dat zonder merge kan.
    pub fn pull(&self) -> Result<PullOutcome> {
        let before = self.status()?;
        if before.branch.is_none() {
            return Err(refused(
                "HEAD staat los van een branch; er is niets om te pullen",
            ));
        }
        let upstream = before
            .upstream
            .ok_or_else(|| refused("deze branch heeft geen upstream; push hem eerst"))?;
        self.fetch()?;
        let status = self.status()?;
        match (status.ahead, status.behind) {
            (_, 0) => Ok(PullOutcome::UpToDate),
            (0, commits) => {
                self.run(&["merge", "--ff-only", "--quiet", &upstream])?;
                Ok(PullOutcome::FastForwarded { commits })
            }
            (ahead, behind) => Ok(PullOutcome::Diverged { ahead, behind }),
        }
    }

    /// Pusht de huidige branch, nooit met force. Heeft de branch nog geen upstream,
    /// dan wordt die ingesteld; de naam ervan komt terug.
    pub fn push(&self) -> Result<Option<String>> {
        let status = self.status()?;
        let branch = status
            .branch
            .ok_or_else(|| refused("HEAD staat los van een branch; er is niets om te pushen"))?;
        if status.upstream.is_some() {
            self.run(&["push", "--quiet"])?;
            return Ok(None);
        }
        let remote = self.default_remote()?;
        self.run(&["push", "--quiet", "--set-upstream", &remote, &branch])?;
        Ok(Some(format!("{remote}/{branch}")))
    }

    /// Staget precies deze bestanden (`git add`).
    pub fn stage(&self, paths: &[&str]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        self.run(&with_paths(&["add"], paths))?;
        Ok(())
    }

    /// Staget alle wijzigingen, ook nieuwe en verwijderde bestanden.
    pub fn stage_all(&self) -> Result<()> {
        self.run(&["add", "--all"])?;
        Ok(())
    }

    /// Haalt deze bestanden uit de index. De wijzigingen in de werkmap blijven staan.
    pub fn unstage(&self, paths: &[&str]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        self.run(&with_paths(&["reset", "--quiet"], paths))?;
        Ok(())
    }

    /// Haalt alles uit de index. De wijzigingen in de werkmap blijven staan.
    pub fn unstage_all(&self) -> Result<()> {
        self.run(&["reset", "--quiet"])?;
        Ok(())
    }

    /// Maakt een commit van wat gestaged is en geeft de hash terug.
    pub fn commit(&self, message: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err(refused("het commitbericht is leeg"));
        }
        let status = self.status()?;
        if status.changes.iter().any(|c| c.conflicted) {
            return Err(refused("er zijn nog conflicten; los die eerst op"));
        }
        if !status.changes.iter().any(|c| c.staged.is_some()) {
            return Err(refused("er is niets gestaged"));
        }
        self.run(&["commit", "--quiet", "-m", message])?;
        let id = self.run(&["rev-parse", "HEAD"])?;
        Ok(id.trim().to_string())
    }

    /// Wisselt naar een branch. Een remote branch (`origin/x`) wordt uitgecheckt als
    /// lokale branch `x` die de remote volgt; bestaat `x` al, dan wordt daarnaar gewisseld.
    /// Geeft de naam van de lokale branch terug.
    pub fn switch(&self, name: &str) -> Result<String> {
        let branches = self.branches()?;
        let branch = branches
            .iter()
            .find(|b| b.name == name)
            .ok_or_else(|| GitError::Refused(format!("branch bestaat niet: {name}")))?;
        match branch.kind {
            BranchKind::Local => {
                self.run(&["switch", "--quiet", name])?;
                Ok(name.to_string())
            }
            BranchKind::Remote => {
                let local = name.split_once('/').map_or(name, |(_, rest)| rest);
                if branches
                    .iter()
                    .any(|b| b.kind == BranchKind::Local && b.name == local)
                {
                    self.run(&["switch", "--quiet", local])?;
                } else {
                    self.run(&["switch", "--quiet", "--track", name])?;
                }
                Ok(local.to_string())
            }
        }
    }
}
