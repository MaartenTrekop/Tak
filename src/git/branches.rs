//! Parser voor `git for-each-ref` over lokale en remote branches.

use super::{GitError, Result};

/// Velden gescheiden door het unit-separator-teken (0x1f), dat niet in refnamen kan voorkomen.
pub(super) const FORMAT: &str = "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(HEAD)%1f%(committerdate:unix)%1f%(subject)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchKind {
    Local,
    Remote,
}

/// Hoe een lokale branch staat ten opzichte van zijn upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tracking {
    /// Geen upstream ingesteld.
    None,
    /// De upstream is ingesteld, maar bestaat niet meer op de remote.
    Gone,
    /// Aantal commits vooruit en achter; (0, 0) betekent gelijk.
    Counts { ahead: u32, behind: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// Korte naam: `main` of `origin/main`.
    pub name: String,
    pub kind: BranchKind,
    /// Commit waar de branch naar wijst.
    pub tip: String,
    pub upstream: Option<String>,
    pub tracking: Tracking,
    /// Dit is de uitgecheckte branch.
    pub is_head: bool,
    /// Tijdstip van de laatste commit (seconden sinds 1970).
    pub last_commit_time: i64,
    pub last_commit_subject: String,
}

fn tracking(upstream: &str, track: &str) -> Result<Tracking> {
    if upstream.is_empty() {
        return Ok(Tracking::None);
    }
    if track == "gone" {
        return Ok(Tracking::Gone);
    }
    let (mut ahead, mut behind) = (0, 0);
    for part in track.split(", ").filter(|p| !p.is_empty()) {
        let bad = || GitError::Parse(format!("unreadable tracking info: {track:?}"));
        let (word, n) = part.split_once(' ').ok_or_else(bad)?;
        let n: u32 = n.parse().map_err(|_| bad())?;
        match word {
            "ahead" => ahead = n,
            "behind" => behind = n,
            _ => return Err(bad()),
        }
    }
    Ok(Tracking::Counts { ahead, behind })
}

pub(super) fn parse(out: &str) -> Result<Vec<Branch>> {
    let mut branches = Vec::new();
    for line in out.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.splitn(7, '\x1f').collect();
        if f.len() != 7 {
            return Err(GitError::Parse(format!(
                "incomplete branch record: {line:?}"
            )));
        }
        let (name, kind) = if let Some(n) = f[0].strip_prefix("refs/heads/") {
            (n, BranchKind::Local)
        } else if let Some(n) = f[0].strip_prefix("refs/remotes/") {
            // origin/HEAD is een verwijzing naar de standaardbranch, geen eigen branch.
            if n.ends_with("/HEAD") {
                continue;
            }
            (n, BranchKind::Remote)
        } else {
            continue;
        };
        branches.push(Branch {
            name: name.to_string(),
            kind,
            tip: f[1].to_string(),
            upstream: (!f[2].is_empty()).then(|| f[2].to_string()),
            tracking: tracking(f[2], f[3])?,
            is_head: f[4] == "*",
            last_commit_time: f[5].parse().unwrap_or(0),
            last_commit_subject: f[6].to_string(),
        });
    }
    Ok(branches)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(fields: [&str; 7]) -> String {
        fields.join("\x1f") + "\n"
    }

    #[test]
    fn leest_lokaal_en_remote() {
        let out = line([
            "refs/heads/main",
            "aaa",
            "origin/main",
            "",
            "*",
            "1700000000",
            "eerste commit",
        ]) + &line([
            "refs/heads/feature/x",
            "bbb",
            "origin/feature/x",
            "ahead 2, behind 3",
            " ",
            "1700000100",
            "werk",
        ]) + &line([
            "refs/remotes/origin/HEAD",
            "aaa",
            "",
            "",
            " ",
            "1700000000",
            "eerste commit",
        ]) + &line([
            "refs/remotes/origin/main",
            "aaa",
            "",
            "",
            " ",
            "1700000000",
            "eerste commit",
        ]);
        let b = parse(&out).unwrap();
        assert_eq!(b.len(), 3, "origin/HEAD telt niet mee");
        assert_eq!(b[0].name, "main");
        assert!(b[0].is_head);
        assert_eq!(
            b[0].tracking,
            Tracking::Counts {
                ahead: 0,
                behind: 0
            }
        );
        assert_eq!(
            b[1].tracking,
            Tracking::Counts {
                ahead: 2,
                behind: 3
            }
        );
        assert_eq!(b[2].kind, BranchKind::Remote);
        assert_eq!(b[2].name, "origin/main");
        assert_eq!(b[2].tracking, Tracking::None);
    }

    #[test]
    fn leest_alleen_vooruit_alleen_achter_en_verdwenen() {
        assert_eq!(
            tracking("o/x", "ahead 4").unwrap(),
            Tracking::Counts {
                ahead: 4,
                behind: 0
            }
        );
        assert_eq!(
            tracking("o/x", "behind 1").unwrap(),
            Tracking::Counts {
                ahead: 0,
                behind: 1
            }
        );
        assert_eq!(tracking("o/x", "gone").unwrap(), Tracking::Gone);
        assert_eq!(tracking("", "").unwrap(), Tracking::None);
        assert!(tracking("o/x", "iets raars").is_err());
    }

    #[test]
    fn onderwerp_mag_scheidingsteken_bevatten() {
        let out = line([
            "refs/heads/a",
            "aaa",
            "",
            "",
            " ",
            "1",
            "titel\x1fmet teken",
        ]);
        assert_eq!(
            parse(&out).unwrap()[0].last_commit_subject,
            "titel\x1fmet teken"
        );
    }
}
