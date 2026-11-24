//! Parser for `git log` with a custom, unambiguous format.

use super::{GitError, Result};

/// Fields separated by 0x1f, commits by 0x1e. The subject comes last.
pub(super) const FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s%x1e";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    /// Parents of the commit; two or more for a merge. Needed to draw the graph.
    pub parents: Vec<String>,
    pub author: String,
    /// Author time (seconds since 1970).
    pub time: i64,
    /// Local and remote branches pointing to this commit.
    pub branches: Vec<String>,
    pub tags: Vec<String>,
    /// HEAD points to this commit.
    pub is_head: bool,
    pub subject: String,
}

impl Commit {
    /// The first seven characters of the hash, as in the commit list.
    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(7)]
    }
}

/// Branches, tags and whether HEAD is here, from `%D`,
/// for example "HEAD -> main, tag: v1.0, origin/main".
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
            // git's marker for the boundary of a shallow clone; not a branch.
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
mod tests;
