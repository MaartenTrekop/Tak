//! Parser voor `git log` met een eigen, eenduidig formaat.

use super::{GitError, Result};

/// Velden gescheiden door 0x1f, commits door 0x1e. Het onderwerp staat als laatste.
pub(super) const FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s%x1e";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    /// Ouders van de commit; twee of meer bij een merge. Nodig om de graph te tekenen.
    pub parents: Vec<String>,
    pub author: String,
    /// Tijdstip van de auteur (seconden sinds 1970).
    pub time: i64,
    /// Lokale en remote branches die naar deze commit wijzen.
    pub branches: Vec<String>,
    pub tags: Vec<String>,
    /// HEAD wijst naar deze commit.
    pub is_head: bool,
    pub subject: String,
}

impl Commit {
    /// De eerste zeven tekens van de hash, zoals in de commitlijst.
    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(7)]
    }
}

/// Branches, tags en of HEAD hier staat, uit `%D`,
/// bijvoorbeeld "HEAD -> main, tag: v1.0, origin/main".
pub(super) fn decorations(d: &str) -> (Vec<String>, Vec<String>, bool) {
    let (mut branches, mut tags, mut is_head) = (Vec::new(), Vec::new(), false);
    for deco in d.split(", ").filter(|d| !d.is_empty()) {
        if let Some(tag) = deco.strip_prefix("tag: ") {
            tags.push(tag.to_string());
        } else if let Some(branch) = deco.strip_prefix("HEAD -> ") {
            is_head = true;
            branches.push(branch.to_string());
        } else if deco == "HEAD" {
            is_head = true;
        } else if deco == "grafted" {
            // Markering van git voor de grens van een ondiepe kloon; geen branch.
        } else if !deco.ends_with("/HEAD") {
            branches.push(deco.to_string());
        }
    }
    (branches, tags, is_head)
}

pub(super) fn parse(out: &str) -> Result<Vec<Commit>> {
    let mut commits = Vec::new();
    for record in out.split('\x1e') {
        let record = record.trim_start_matches('\n');
        if record.is_empty() {
            continue;
        }
        let f: Vec<&str> = record.splitn(6, '\x1f').collect();
        if f.len() != 6 {
            return Err(GitError::Parse(format!(
                "incomplete log record: {record:?}"
            )));
        }
        let mut commit = Commit {
            id: f[0].to_string(),
            parents: f[1]
                .split(' ')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect(),
            author: f[2].to_string(),
            time: f[3]
                .parse()
                .map_err(|_| GitError::Parse(format!("unreadable time: {:?}", f[3])))?,
            branches: Vec::new(),
            tags: Vec::new(),
            is_head: false,
            subject: f[5].to_string(),
        };
        let (branches, tags, is_head) = decorations(f[4]);
        commit.branches = branches;
        commit.tags = tags;
        commit.is_head = is_head;
        commits.push(commit);
    }
    Ok(commits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leest_commits_met_labels() {
        let out = "aaaaaaaaaa\x1fbbbb cccc\x1fSanne\x1f1700000200\x1fHEAD -> main, tag: v2.4, origin/main, origin/HEAD\x1fmerge: export\x1e\n\
                   bbbb\x1f\x1fDaan\x1f1700000100\x1f\x1feerste commit\x1e\n";
        let c = parse(out).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].short_id(), "aaaaaaa");
        assert_eq!(c[0].parents, vec!["bbbb", "cccc"]);
        assert!(c[0].is_head);
        assert_eq!(c[0].branches, vec!["main", "origin/main"]);
        assert_eq!(c[0].tags, vec!["v2.4"]);
        assert_eq!(c[1].parents.len(), 0);
        assert!(!c[1].is_head);
        assert_eq!(c[1].subject, "eerste commit");
    }

    #[test]
    fn losse_head_zonder_branch() {
        let c = parse("aaaa\x1f\x1fJij\x1f1\x1fHEAD\x1ftest\x1e\n").unwrap();
        assert!(c[0].is_head);
        assert!(c[0].branches.is_empty());
    }

    #[test]
    fn grens_van_ondiepe_kloon_is_geen_branch() {
        let c = parse("aaaa\x1f\x1fJij\x1f1\x1fHEAD -> main, grafted, origin/main\x1ftest\x1e\n")
            .unwrap();
        assert_eq!(c[0].branches, vec!["main", "origin/main"]);
    }

    #[test]
    fn lege_uitvoer_is_lege_historie() {
        assert!(parse("").unwrap().is_empty());
    }

    #[test]
    fn kapotte_regel_geeft_fout() {
        assert!(parse("aaaa\x1fbbbb\x1e").is_err());
        assert!(parse("a\x1f\x1fx\x1fgeen-getal\x1f\x1fs\x1e").is_err());
    }
}
