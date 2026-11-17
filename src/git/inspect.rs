//! Alleen lezen: details van een commit, zoeken in de historie, de historie van één
//! bestand en blame. Niets hier verandert de repository.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

use super::{diff, log, Commit, FileDiff, GitError, Refusal, Repo, Result};

/// Hoeveel regels blame maximaal teruggeeft.
const BLAME_LINES: usize = 20_000;

/// Hoe een bestand in een commit veranderde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
}

impl FileStatus {
    fn parse(letter: &str) -> Option<FileStatus> {
        Some(match letter.chars().next()? {
            'A' => FileStatus::Added,
            'M' => FileStatus::Modified,
            'D' => FileStatus::Deleted,
            'R' => FileStatus::Renamed,
            'C' => FileStatus::Copied,
            'T' => FileStatus::TypeChanged,
            _ => return None,
        })
    }
}

/// Eén bestand in een commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub status: FileStatus,
    pub path: String,
    /// Het oude pad bij een hernoeming of kopie.
    pub old_path: Option<String>,
    /// Toegevoegde en verwijderde regels; `None` bij een binair bestand.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// Alles over één commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetails {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Tijdstip van de auteur (seconden sinds 1970).
    pub time: i64,
    pub committer: String,
    pub commit_time: i64,
    pub subject: String,
    /// Het bericht na de eerste regel, zonder lege regels aan het eind.
    pub body: String,
    pub branches: Vec<String>,
    pub tags: Vec<String>,
    pub is_head: bool,
    /// De bestanden ten opzichte van de eerste ouder (bij een merge: wat de merge binnenhaalde).
    pub files: Vec<FileChange>,
}

/// Waarin zoeken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchField {
    /// Bericht, auteur of bestandsnaam.
    All,
    Message,
    Author,
    File,
}

/// Een commit in de historie van één bestand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCommit {
    pub commit: Commit,
    /// Het pad van het bestand in deze commit (het kan later hernoemd zijn).
    pub path: String,
    pub old_path: Option<String>,
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// Wie een regel het laatst veranderde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameCommit {
    pub id: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
    /// Nog niet gecommit (regels uit de werkmap).
    pub uncommitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameLine {
    pub commit: String,
    pub line: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Blame {
    pub lines: Vec<BlameLine>,
    /// De commits die in `lines` voorkomen, in volgorde van eerste voorkomen.
    pub commits: Vec<BlameCommit>,
    pub truncated: bool,
}

/// Een commit-id: 4 tot 64 hexadecimale tekens. Zo kan er nooit een optie of
/// iets anders dan een commit als argument naar git gaan.
pub(super) fn check_rev(rev: &str) -> Result<()> {
    let ok = (4..=64).contains(&rev.len()) && rev.chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(GitError::Refused(Refusal::BadCommit(rev.to_string())))
    }
}

/// Een pad binnen de werkmap: relatief, zonder `..` of een stationsletter.
pub(super) fn check_path(path: &str) -> Result<()> {
    let ok = !path.is_empty()
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(())
    } else {
        Err(GitError::Refused(Refusal::BadPath(path.to_string())))
    }
}

fn check_query(query: &str) -> Result<&str> {
    let q = query.trim();
    if q.is_empty() || q.len() > 200 || q.chars().any(char::is_control) {
        return Err(GitError::Refused(Refusal::BadQuery));
    }
    Ok(q)
}

/// Tekens die in een glob iets betekenen, voorafgegaan door een backslash.
fn glob_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Eén regel van `--numstat`: toegevoegd, verwijderd, nieuw pad en het oude pad bij een hernoeming.
type Numstat = (Option<u32>, Option<u32>, String, Option<String>);

/// `a\tb\tpad` of, bij een hernoeming, `a\tb\tmap/{oud => nieuw}/x`.
fn parse_numstat(line: &str) -> Option<Numstat> {
    let mut parts = line.splitn(3, '\t');
    let added = parts.next()?;
    let removed = parts.next()?;
    let path = parts.next()?;
    let (old, new) = split_rename(path);
    Some((added.parse().ok(), removed.parse().ok(), new, old))
}

/// `map/{oud => nieuw}/x` wordt (`map/oud/x`, `map/nieuw/x`); `oud => nieuw` wordt (`oud`, `nieuw`).
fn split_rename(path: &str) -> (Option<String>, String) {
    if let (Some(open), Some(close)) = (path.find('{'), path.rfind('}')) {
        if let Some((a, b)) = path[open + 1..close].split_once(" => ") {
            let (pre, post) = (&path[..open], &path[close + 1..]);
            let join = |mid: &str| format!("{pre}{mid}{post}").replace("//", "/");
            return (Some(join(a)), join(b));
        }
    }
    match path.split_once(" => ") {
        Some((a, b)) => (Some(a.to_string()), b.to_string()),
        None => (None, path.to_string()),
    }
}

impl Repo {
    /// De boom waartegen een commit vergeleken wordt: de eerste ouder, of een lege boom
    /// bij de allereerste commit.
    fn base_of(&self, parents: &[String]) -> Result<String> {
        match parents.first() {
            Some(p) => Ok(p.clone()),
            None => Ok(self
                .run(&["hash-object", "-t", "tree", "--stdin"])?
                .trim()
                .to_string()),
        }
    }

    /// Alle details van één commit, met de gewijzigde bestanden.
    pub fn commit_details(&self, rev: &str) -> Result<CommitDetails> {
        check_rev(rev)?;
        let out = self.run(&[
            "show",
            "-s",
            "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ct%x1f%D%x1f%s%x1f%b",
            rev,
            "--",
        ])?;
        let f: Vec<&str> = out.splitn(10, '\x1f').collect();
        if f.len() != 10 {
            return Err(GitError::Parse(format!("incomplete commit: {out:?}")));
        }
        let time = |s: &str| {
            s.parse::<i64>()
                .map_err(|_| GitError::Parse(format!("unreadable time: {s:?}")))
        };
        let parents: Vec<String> = f[1].split_whitespace().map(String::from).collect();
        let (branches, tags, is_head) = log::decorations(f[7]);
        let base = self.base_of(&parents)?;
        let files = self.changed_files(&base, f[0])?;
        Ok(CommitDetails {
            id: f[0].to_string(),
            parents,
            author: f[2].to_string(),
            email: f[3].to_string(),
            time: time(f[4])?,
            committer: f[5].to_string(),
            commit_time: time(f[6])?,
            subject: f[8].to_string(),
            body: f[9].trim_end().to_string(),
            branches,
            tags,
            is_head,
            files,
        })
    }

    fn changed_files(&self, base: &str, id: &str) -> Result<Vec<FileChange>> {
        let names = self.run(&[
            "diff-tree",
            "-r",
            "-M",
            "-z",
            "--no-commit-id",
            "--name-status",
            base,
            id,
        ])?;
        let mut files = Vec::new();
        let mut parts = names.split('\0').filter(|p| !p.is_empty());
        while let Some(status) = parts.next() {
            let Some(kind) = FileStatus::parse(status) else {
                return Err(GitError::Parse(format!("unknown status {status:?}")));
            };
            let first = parts.next().unwrap_or_default().to_string();
            let (path, old_path) = if matches!(kind, FileStatus::Renamed | FileStatus::Copied) {
                (parts.next().unwrap_or_default().to_string(), Some(first))
            } else {
                (first, None)
            };
            files.push(FileChange {
                status: kind,
                path,
                old_path,
                added: None,
                removed: None,
            });
        }
        // Aantallen regels: per nieuw pad. Met -z staat een hernoeming als "a\tb\t\0oud\0nieuw".
        let counts = self.run(&[
            "diff-tree",
            "-r",
            "-M",
            "-z",
            "--no-commit-id",
            "--numstat",
            base,
            id,
        ])?;
        let mut by_path: HashMap<String, (Option<u32>, Option<u32>)> = HashMap::new();
        let mut parts = counts.split('\0');
        while let Some(entry) = parts.next() {
            if entry.is_empty() {
                continue;
            }
            let mut cols = entry.splitn(3, '\t');
            let (a, r) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""));
            let mut path = cols.next().unwrap_or("").to_string();
            if path.is_empty() {
                let _old = parts.next();
                path = parts.next().unwrap_or("").to_string();
            }
            by_path.insert(path, (a.parse().ok(), r.parse().ok()));
        }
        for file in &mut files {
            if let Some((a, r)) = by_path.get(&file.path) {
                file.added = *a;
                file.removed = *r;
            }
        }
        Ok(files)
    }

    /// De wijzigingen in één bestand van een commit, ten opzichte van de eerste ouder.
    /// Bij een hernoeming hoort `old_path` erbij, anders lijkt het een nieuw bestand.
    pub fn commit_diff(&self, rev: &str, path: &str, old_path: Option<&str>) -> Result<FileDiff> {
        check_rev(rev)?;
        check_path(path)?;
        if let Some(old) = old_path {
            check_path(old)?;
        }
        let parents = self.run(&["show", "-s", "--format=%P", rev, "--"])?;
        let parents: Vec<String> = parents.split_whitespace().map(String::from).collect();
        let base = self.base_of(&parents)?;
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-M",
            &base,
            rev,
            "--",
        ];
        if let Some(old) = old_path {
            args.push(old);
        }
        args.push(path);
        Ok(diff::parse(&self.run(&args)?))
    }

    /// Zoekt commits. Zonder `all_branches` alleen in de geschiedenis van HEAD.
    /// Hoofdletters tellen niet; de zoektekst is letterlijk, geen patroon.
    pub fn search(
        &self,
        query: &str,
        field: SearchField,
        all_branches: bool,
        limit: usize,
    ) -> Result<Vec<Commit>> {
        let q = check_query(query)?;
        let n = format!("-n{}", limit.clamp(1, 1000));
        let run = |extra: &[&str], paths: &[&str]| -> Result<Vec<Commit>> {
            let mut args = vec!["log", "--date-order", log::FORMAT, &n, "-i"];
            args.extend_from_slice(extra);
            if all_branches {
                args.extend(["--branches", "--remotes", "HEAD"]);
            } else {
                args.push("HEAD");
            }
            args.push("--");
            args.extend_from_slice(paths);
            match self.run(&args) {
                Ok(out) => log::parse(&out),
                // Nog geen commits: niets gevonden.
                Err(GitError::Failed { .. }) if self.is_unborn() => Ok(Vec::new()),
                Err(e) => Err(e),
            }
        };
        let grep = format!("--grep={q}");
        let author = format!("--author={q}");
        let glob = glob_escape(q);
        let file_spec = format!(":(icase,glob)**/*{glob}*");
        let dir_spec = format!(":(icase,glob)**/*{glob}*/**");
        let mut found = match field {
            SearchField::Message => run(&["-F", &grep], &[])?,
            SearchField::Author => run(&["-F", &author], &[])?,
            SearchField::File => run(&[], &[&file_spec, &dir_spec])?,
            SearchField::All => {
                let mut all = run(&["-F", &grep], &[])?;
                all.extend(run(&["-F", &author], &[])?);
                all.extend(run(&[], &[&file_spec, &dir_spec])?);
                all
            }
        };
        let mut seen = HashSet::new();
        found.retain(|c| seen.insert(c.id.clone()));
        found.sort_by_key(|c| std::cmp::Reverse(c.time));
        found.truncate(limit.clamp(1, 1000));
        Ok(found)
    }

    /// De commits die een bestand veranderden, nieuwste eerst, ook van voor een hernoeming.
    pub fn file_history(&self, path: &str, limit: usize) -> Result<Vec<FileCommit>> {
        check_path(path)?;
        let n = format!("-n{}", limit.clamp(1, 1000));
        let format = "--format=%x1e%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s";
        let out = self.run(&[
            "--literal-pathspecs",
            "log",
            "--follow",
            "-M",
            format,
            "--numstat",
            &n,
            "HEAD",
            "--",
            path,
        ]);
        let out = match out {
            Ok(out) => out,
            Err(GitError::Failed { .. }) if self.is_unborn() => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut result = Vec::new();
        for record in out.split('\x1e').filter(|r| !r.trim().is_empty()) {
            let mut lines = record.lines();
            let header = lines.next().unwrap_or_default();
            let mut commits = log::parse(&format!("{header}\x1e"))?;
            let Some(commit) = commits.pop() else {
                continue;
            };
            let numstat = lines.find(|l| !l.trim().is_empty()).and_then(parse_numstat);
            let (added, removed, file_path, old_path) = match numstat {
                Some((a, r, p, o)) => (a, r, p, o),
                // Een merge zonder eigen wijziging in dit bestand: het pad van de nieuwere commit.
                None => (
                    None,
                    None,
                    result
                        .last()
                        .map_or(path.to_string(), |c: &FileCommit| c.path.clone()),
                    None,
                ),
            };
            result.push(FileCommit {
                commit,
                path: file_path,
                old_path,
                added,
                removed,
            });
        }
        Ok(result)
    }

    /// Per regel van een bestand (zoals het in HEAD staat) de commit die hem het laatst veranderde.
    pub fn blame(&self, path: &str) -> Result<Blame> {
        check_path(path)?;
        let out = self.run(&["blame", "--porcelain", "HEAD", "--", path])?;
        let mut blame = Blame::default();
        let mut known: HashMap<String, usize> = HashMap::new();
        let mut current: Option<(String, u32)> = None;
        for line in out.lines() {
            if let Some(text) = line.strip_prefix('\t') {
                let Some((commit, number)) = current.take() else {
                    continue;
                };
                if blame.lines.len() >= BLAME_LINES {
                    blame.truncated = true;
                    break;
                }
                blame.lines.push(BlameLine {
                    commit,
                    line: number,
                    text: text.trim_end_matches('\r').to_string(),
                });
                continue;
            }
            let mut words = line.split(' ');
            let first = words.next().unwrap_or_default();
            if first.len() >= 40 && first.chars().all(|c| c.is_ascii_hexdigit()) {
                let number = words.nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
                if !known.contains_key(first) {
                    known.insert(first.to_string(), blame.commits.len());
                    blame.commits.push(BlameCommit {
                        id: first.to_string(),
                        author: String::new(),
                        time: 0,
                        summary: String::new(),
                        uncommitted: first.chars().all(|c| c == '0'),
                    });
                }
                current = Some((first.to_string(), number));
                continue;
            }
            let Some((id, _)) = &current else { continue };
            let Some(&index) = known.get(id) else {
                continue;
            };
            let info = &mut blame.commits[index];
            if let Some(v) = line.strip_prefix("author ") {
                info.author = v.to_string();
            } else if let Some(v) = line.strip_prefix("author-time ") {
                info.time = v.parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("summary ") {
                info.summary = v.to_string();
            }
        }
        Ok(blame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hernoemingen_uit_numstat() {
        assert_eq!(split_rename("src/a.rs"), (None, "src/a.rs".into()));
        assert_eq!(
            split_rename("oud.rs => nieuw.rs"),
            (Some("oud.rs".into()), "nieuw.rs".into())
        );
        assert_eq!(
            split_rename("src/{oud => nieuw}/x.rs"),
            (Some("src/oud/x.rs".into()), "src/nieuw/x.rs".into())
        );
        assert_eq!(
            split_rename("src/{ => sub}/x.rs"),
            (Some("src/x.rs".into()), "src/sub/x.rs".into())
        );
        assert_eq!(
            parse_numstat("3\t1\ta.rs"),
            Some((Some(3), Some(1), "a.rs".into(), None))
        );
        assert_eq!(
            parse_numstat("-\t-\tlogo.png"),
            Some((None, None, "logo.png".into(), None))
        );
    }

    #[test]
    fn alleen_hashes_en_paden_binnen_de_werkmap() {
        assert!(check_rev("a41c9e2").is_ok());
        for bad in ["", "abc", "--all", "HEAD", "a41c9e2 x", "g41c9e2"] {
            assert!(check_rev(bad).is_err(), "{bad}");
        }
        assert!(check_path("src/a.rs").is_ok());
        for bad in ["", "../a", "/etc/passwd", "a/../../b"] {
            assert!(check_path(bad).is_err(), "{bad}");
        }
        assert!(check_query("  ").is_err());
        assert!(check_query("a\nb").is_err());
        assert_eq!(check_query(" status ").unwrap(), "status");
        assert_eq!(glob_escape("a*[b]?"), "a\\*\\[b\\]\\?");
    }
}
