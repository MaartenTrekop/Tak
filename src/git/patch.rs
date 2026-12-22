//! Staging, unstaging and discarding by line or by hunk.
//!
//! The UI shows a diff (unstaged or staged) and sends back the numbers of the
//! selected lines; those numbers are positions in `FileDiff::lines`. Here a patch is
//! built from them that touches only those lines, and `git apply` applies it.

use super::diff::{self, FileDiff};
use super::inspect::check_path;
use super::{run_input, ChangeKind, GitError, Refusal, Repo, Result};

fn refused(reason: Refusal) -> GitError {
    GitError::Refused(reason)
}

/// Builds a patch from the raw diff of one file with only the selected lines.
///
/// Works on bytes and splits only on `\n`: a line can end with `\r\n` and does not have to be
/// UTF-8. git compares the patch with the file byte for byte.
///
/// `selected` are positions as `diff::parse` counts them (header, `+`, `-` and context lines).
/// Forward (`reverse == false`): unselected `-` become context, unselected `+` are dropped.
/// Reverse (for `git apply -R`): unselected `+` become context, unselected `-` are dropped.
/// Returns `None` if no selected change is included.
pub(super) fn build_patch(raw: &[u8], selected: &[usize], reverse: bool) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    let mut hunk: Vec<u8> = Vec::new();
    let mut hunk_used = false;
    let mut in_hunk = false;
    let mut index = 0usize;
    let mut last_kept = false;
    let mut any = false;

    // A hunk counts only if a selected change is in it.
    let flush = |hunk: &mut Vec<u8>, used: &mut bool, out: &mut Vec<u8>| {
        if *used {
            out.extend_from_slice(hunk);
        }
        hunk.clear();
        *used = false;
    };
    let add = |to: &mut Vec<u8>, sign: &[u8], line: &[u8]| {
        to.extend_from_slice(sign);
        to.extend_from_slice(line);
        to.push(b'\n');
    };

    for line in raw.split_inclusive(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        if line.starts_with(b"diff --git ") {
            // One file per patch; a second file does not belong to it.
            if in_hunk || !out.is_empty() {
                break;
            }
            add(&mut out, b"", line);
            continue;
        }
        if line.starts_with(b"@@") {
            flush(&mut hunk, &mut hunk_used, &mut out);
            add(&mut hunk, b"", line);
            in_hunk = true;
            index += 1;
            continue;
        }
        if !in_hunk {
            add(&mut out, b"", line);
            continue;
        }
        if line.starts_with(b"\\") {
            // "\ No newline at end of file" belongs to the line before it.
            if last_kept {
                add(&mut hunk, b"", line);
            }
            continue;
        }
        let (sign, text) = line.split_at(line.len().min(1));
        let picked = selected.contains(&index);
        index += 1;
        let kept = match (sign, picked, reverse) {
            (b" ", _, _) => Some(sign),
            (b"-" | b"+", true, _) => {
                hunk_used = true;
                any = true;
                Some(sign)
            }
            (b"-", false, false) | (b"+", false, true) => Some(b" ".as_slice()),
            (b"-", false, true) | (b"+", false, false) => None,
            _ => Some(sign),
        };
        last_kept = kept.is_some();
        if let Some(sign) = kept {
            add(&mut hunk, sign, text);
        }
    }
    flush(&mut hunk, &mut hunk_used, &mut out);
    any.then_some(out)
}

/// A patch that adds a new file with only the selected lines.
fn new_file_patch(path: &str, content: &[u8], selected: &[usize]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut n = 0;
    // Position 0 is the header the UI shows for a new file.
    for (i, line) in content.split_inclusive(|b| *b == b'\n').enumerate() {
        if !selected.contains(&(i + 1)) {
            continue;
        }
        n += 1;
        body.push(b'+');
        body.extend_from_slice(line);
        if !line.ends_with(b"\n") {
            body.extend_from_slice(b"\n\\ No newline at end of file\n");
        }
    }
    if n == 0 {
        return None;
    }
    let mut patch = format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{n} @@\n"
    )
    .into_bytes();
    patch.extend_from_slice(&body);
    Some(patch)
}

/// Whether git calls this diff binary. Only the lines before the first hunk say so; the
/// file itself may well contain that text.
fn is_binary(raw: &[u8]) -> bool {
    raw.split(|b| *b == b'\n')
        .take_while(|l| !l.starts_with(b"@@"))
        .any(|l| l.starts_with(b"Binary files ") || l.starts_with(b"GIT binary patch"))
}

impl Repo {
    fn is_untracked(&self, path: &str) -> Result<bool> {
        Ok(self.status()?.changes.iter().any(|c| {
            c.path == path && c.staged.is_none() && c.unstaged == Some(ChangeKind::Untracked)
        }))
    }

    /// The diff in the form `git apply` needs, whatever the user's own settings for showing
    /// a diff are (such as `diff.noprefix` or a text conversion).
    fn raw_diff(&self, path: &str, staged: bool) -> Result<Vec<u8>> {
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ];
        if staged {
            args.push("--cached");
        }
        args.extend(["--", path]);
        self.run_bytes(&args)
    }

    /// The changes in one file: not staged yet (working tree against index) or staged
    /// (index against HEAD). The line numbers from this go back to `stage_lines` and co.
    pub fn diff_view(&self, path: &str, staged: bool) -> Result<FileDiff> {
        check_path(path)?;
        if !staged && self.is_untracked(path)? {
            let bytes = std::fs::read(self.root().join(path)).unwrap_or_default();
            let mut d = diff::from_new_file(&bytes);
            if !d.binary {
                let n = d.lines.len();
                d.lines.insert(
                    0,
                    diff::DiffLine {
                        kind: diff::LineKind::Hunk,
                        text: format!("@@ -0,0 +1,{n} @@"),
                    },
                );
            }
            return Ok(d);
        }
        Ok(diff::parse_bytes(&self.raw_diff(path, staged)?))
    }

    fn apply(&self, patch: &[u8], cached: bool, reverse: bool) -> Result<()> {
        let mut args = vec!["apply", "--recount", "--whitespace=nowarn"];
        if cached {
            args.push("--cached");
        }
        if reverse {
            args.push("-R");
        }
        args.push("-");
        run_input(self.root(), &args, patch)?;
        Ok(())
    }

    fn check_partial(&self, path: &str, staged: bool) -> Result<Vec<u8>> {
        check_path(path)?;
        let raw = self.raw_diff(path, staged)?;
        if is_binary(&raw) {
            return Err(refused(Refusal::PartialNotPossible(path.to_string())));
        }
        Ok(raw)
    }

    /// Stages only the selected lines from the "not staged" diff.
    pub fn stage_lines(&self, path: &str, lines: &[usize]) -> Result<()> {
        check_path(path)?;
        if self.is_untracked(path)? {
            let bytes = std::fs::read(self.root().join(path)).map_err(GitError::Spawn)?;
            if bytes.iter().take(8000).any(|b| *b == 0) {
                return Err(refused(Refusal::PartialNotPossible(path.to_string())));
            }
            // As git would store the file, for example with line endings according to autocrlf.
            let id = self.run(&["hash-object", "-w", "--", path])?;
            let stored = self.run_bytes(&["cat-file", "blob", id.trim()])?;
            let patch = new_file_patch(path, &stored, lines)
                .ok_or_else(|| refused(Refusal::NothingSelected))?;
            return self.apply(&patch, true, false);
        }
        let raw = self.check_partial(path, false)?;
        let patch =
            build_patch(&raw, lines, false).ok_or_else(|| refused(Refusal::NothingSelected))?;
        self.apply(&patch, true, false)
    }

    /// Removes only the selected lines from the index ("staged" diff).
    pub fn unstage_lines(&self, path: &str, lines: &[usize]) -> Result<()> {
        let raw = self.check_partial(path, true)?;
        let patch =
            build_patch(&raw, lines, true).ok_or_else(|| refused(Refusal::NothingSelected))?;
        self.apply(&patch, true, true)
    }

    /// Discards the selected lines from the working tree ("not staged" diff). First a
    /// copy of the working tree goes to the stashed changes.
    pub fn discard_lines(&self, path: &str, lines: &[usize]) -> Result<()> {
        if self.is_untracked(path)? {
            return Err(refused(Refusal::PartialNotPossible(path.to_string())));
        }
        let raw = self.check_partial(path, false)?;
        let patch =
            build_patch(&raw, lines, true).ok_or_else(|| refused(Refusal::NothingSelected))?;
        self.backup(&format!("Discarded by Tak: lines in {path}"))?;
        self.apply(&patch, false, true)
    }
}

#[cfg(test)]
mod tests;
