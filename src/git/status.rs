//! Parser voor `git status --porcelain=v2 --branch -z`.

use super::{GitError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// Naam van de huidige branch; `None` bij een losse HEAD.
    pub branch: Option<String>,
    /// Upstream van de huidige branch, bijvoorbeeld `origin/main`.
    pub upstream: Option<String>,
    /// Aantal commits vooruit op de upstream.
    pub ahead: u32,
    /// Aantal commits achter op de upstream.
    pub behind: u32,
    pub changes: Vec<Change>,
}

impl Status {
    pub fn is_clean(&self) -> bool {
        self.changes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    /// Het oude pad bij een hernoeming of kopie.
    pub original_path: Option<String>,
    /// Wat er in de index (gestaged) is veranderd.
    pub staged: Option<ChangeKind>,
    /// Wat er in de werkmap (niet gestaged) is veranderd.
    pub unstaged: Option<ChangeKind>,
    /// Het bestand zit in een merge-conflict.
    pub conflicted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Untracked,
}

fn kind(c: char) -> Option<ChangeKind> {
    match c {
        'A' => Some(ChangeKind::Added),
        'M' => Some(ChangeKind::Modified),
        'D' => Some(ChangeKind::Deleted),
        'R' => Some(ChangeKind::Renamed),
        'C' => Some(ChangeKind::Copied),
        'T' => Some(ChangeKind::TypeChanged),
        _ => None, // '.' = ongewijzigd
    }
}

/// Haalt het veld op positie `index` op, waarbij het laatste veld (het pad) spaties mag bevatten.
fn field(record: &str, fields: usize, index: usize) -> Result<&str> {
    record
        .splitn(fields, ' ')
        .nth(index)
        .ok_or_else(|| GitError::Parse(format!("status record too short: {record:?}")))
}

fn xy(record: &str) -> Result<(char, char)> {
    let mut chars = field(record, 3, 1)?.chars();
    match (chars.next(), chars.next()) {
        (Some(x), Some(y)) => Ok((x, y)),
        _ => Err(GitError::Parse(format!(
            "status record without XY: {record:?}"
        ))),
    }
}

pub(super) fn parse(out: &str) -> Result<Status> {
    let mut status = Status::default();
    let mut records = out.split('\0').filter(|r| !r.is_empty());

    while let Some(record) = records.next() {
        if let Some(header) = record.strip_prefix("# ") {
            if let Some(head) = header.strip_prefix("branch.head ") {
                status.branch = (head != "(detached)").then(|| head.to_string());
            } else if let Some(up) = header.strip_prefix("branch.upstream ") {
                status.upstream = Some(up.to_string());
            } else if let Some(ab) = header.strip_prefix("branch.ab ") {
                let mut parts = ab.split(' ');
                let num = |p: Option<&str>, sign: char| -> Result<u32> {
                    p.and_then(|v| v.strip_prefix(sign))
                        .and_then(|v| v.parse().ok())
                        .ok_or_else(|| GitError::Parse(format!("unreadable branch.ab: {ab:?}")))
                };
                status.ahead = num(parts.next(), '+')?;
                status.behind = num(parts.next(), '-')?;
            }
            continue;
        }

        let change = match record.as_bytes()[0] {
            b'1' => {
                let (x, y) = xy(record)?;
                Change {
                    path: field(record, 9, 8)?.to_string(),
                    original_path: None,
                    staged: kind(x),
                    unstaged: kind(y),
                    conflicted: false,
                }
            }
            b'2' => {
                let (x, y) = xy(record)?;
                // Bij -z staat het oude pad in het volgende record.
                let original = records
                    .next()
                    .ok_or_else(|| GitError::Parse("rename without original path".into()))?;
                Change {
                    path: field(record, 10, 9)?.to_string(),
                    original_path: Some(original.to_string()),
                    staged: kind(x),
                    unstaged: kind(y),
                    conflicted: false,
                }
            }
            b'u' => Change {
                path: field(record, 11, 10)?.to_string(),
                original_path: None,
                staged: None,
                unstaged: None,
                conflicted: true,
            },
            b'?' => Change {
                path: field(record, 2, 1)?.to_string(),
                original_path: None,
                staged: None,
                unstaged: Some(ChangeKind::Untracked),
                conflicted: false,
            },
            b'!' => continue, // genegeerde bestanden tonen we niet
            _ => {
                return Err(GitError::Parse(format!(
                    "unknown status record: {record:?}"
                )))
            }
        };
        status.changes.push(change);
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leest_branch_en_vooruit_achter() {
        let out = "# branch.oid abc\0# branch.head feature/x\0# branch.upstream origin/feature/x\0# branch.ab +2 -3\0";
        let s = parse(out).unwrap();
        assert_eq!(s.branch.as_deref(), Some("feature/x"));
        assert_eq!(s.upstream.as_deref(), Some("origin/feature/x"));
        assert_eq!((s.ahead, s.behind), (2, 3));
        assert!(s.is_clean());
    }

    #[test]
    fn losse_head_heeft_geen_branch() {
        let s = parse("# branch.oid abc\0# branch.head (detached)\0").unwrap();
        assert_eq!(s.branch, None);
    }

    #[test]
    fn leest_gestaged_en_niet_gestaged() {
        let out = "1 M. N... 100644 100644 100644 aaa bbb src/a.rs\0\
                   1 .M N... 100644 100644 100644 aaa aaa pad met spatie.txt\0\
                   1 A. N... 000000 100644 100644 000 bbb nieuw.rs\0\
                   ? los bestand.txt\0";
        let s = parse(out).unwrap();
        assert_eq!(s.changes.len(), 4);
        assert_eq!(s.changes[0].staged, Some(ChangeKind::Modified));
        assert_eq!(s.changes[0].unstaged, None);
        assert_eq!(s.changes[1].path, "pad met spatie.txt");
        assert_eq!(s.changes[1].unstaged, Some(ChangeKind::Modified));
        assert_eq!(s.changes[2].staged, Some(ChangeKind::Added));
        assert_eq!(s.changes[3].path, "los bestand.txt");
        assert_eq!(s.changes[3].unstaged, Some(ChangeKind::Untracked));
    }

    #[test]
    fn leest_hernoeming_met_oud_pad() {
        let out = "2 R. N... 100644 100644 100644 aaa aaa R100 nieuw naam.rs\0oud naam.rs\0? x\0";
        let s = parse(out).unwrap();
        assert_eq!(s.changes[0].path, "nieuw naam.rs");
        assert_eq!(s.changes[0].original_path.as_deref(), Some("oud naam.rs"));
        assert_eq!(s.changes[0].staged, Some(ChangeKind::Renamed));
        assert_eq!(s.changes[1].path, "x");
    }

    #[test]
    fn leest_conflict() {
        let out = "u UU N... 100644 100644 100644 100644 a b c src/status.rs\0";
        let s = parse(out).unwrap();
        assert!(s.changes[0].conflicted);
        assert_eq!(s.changes[0].path, "src/status.rs");
    }

    #[test]
    fn kapotte_regel_geeft_fout() {
        assert!(parse("1 M.\0").is_err());
        assert!(parse("x iets\0").is_err());
    }
}
