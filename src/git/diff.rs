//! Parser for `git diff` of a single file, for the preview next to the file list.

use super::encoding;

/// The preview shows no more lines than this; the rest is cut off.
const MAX_LINES: usize = 2000;
/// A new file larger than this is not read.
const MAX_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// The header line of a hunk: `@@ -12,7 +12,8 @@`.
    Hunk,
    Added,
    Removed,
    Context,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// The line without the leading character; for a hunk header the whole line.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDiff {
    pub lines: Vec<DiffLine>,
    pub added: u32,
    pub removed: u32,
    /// Not a text file; there are no lines to show.
    pub binary: bool,
    /// The preview has been truncated.
    pub truncated: bool,
}

impl FileDiff {
    fn push(&mut self, kind: LineKind, text: &str) {
        match kind {
            LineKind::Added => self.added += 1,
            LineKind::Removed => self.removed += 1,
            _ => {}
        }
        if self.lines.len() < MAX_LINES {
            self.lines.push(DiffLine {
                kind,
                text: text.to_string(),
            });
        } else {
            self.truncated = true;
        }
    }
}

/// Like [`parse`], for output of git as it is: the lines of the file can be in another encoding.
pub(super) fn parse_bytes(out: &[u8]) -> FileDiff {
    parse(&encoding::shown(out))
}

pub(super) fn parse(out: &str) -> FileDiff {
    let mut diff = FileDiff::default();
    let mut in_hunk = false;
    for line in out.lines() {
        if line.starts_with("diff --git ") {
            in_hunk = false;
        } else if line.starts_with("@@") {
            in_hunk = true;
            diff.push(LineKind::Hunk, line);
        } else if !in_hunk {
            if line.starts_with("Binary files ") {
                diff.binary = true;
            }
        } else if let Some(text) = line.strip_prefix('+') {
            diff.push(LineKind::Added, text);
        } else if let Some(text) = line.strip_prefix('-') {
            diff.push(LineKind::Removed, text);
        } else if let Some(text) = line.strip_prefix(' ') {
            diff.push(LineKind::Context, text);
        }
        // We skip lines like "\ No newline at end of file".
    }
    diff
}

/// A file git does not know yet: every line counts as added.
pub(super) fn from_new_file(bytes: &[u8]) -> FileDiff {
    let mut diff = FileDiff::default();
    if bytes.iter().take(8000).any(|b| *b == 0) {
        diff.binary = true;
        return diff;
    }
    diff.truncated = bytes.len() > MAX_BYTES;
    for line in encoding::shown(&bytes[..bytes.len().min(MAX_BYTES)]).lines() {
        diff.push(LineKind::Added, line);
    }
    diff
}

#[cfg(test)]
mod tests;
