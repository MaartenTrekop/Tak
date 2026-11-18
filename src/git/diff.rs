//! Parser voor `git diff` van één bestand, voor het voorbeeld naast de bestandenlijst.

/// Meer regels dan dit toont het voorbeeld niet; de rest wordt afgekapt.
const MAX_LINES: usize = 2000;
/// Een nieuw bestand groter dan dit wordt niet ingelezen.
const MAX_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// De kopregel van een blok: `@@ -12,7 +12,8 @@`.
    Hunk,
    Added,
    Removed,
    Context,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// De regel zonder het teken vooraan; bij een blokkop de hele regel.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileDiff {
    pub lines: Vec<DiffLine>,
    pub added: u32,
    pub removed: u32,
    /// Geen tekstbestand; er zijn geen regels om te tonen.
    pub binary: bool,
    /// Het voorbeeld is ingekort.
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
        // Regels als "\ No newline at end of file" slaan we over.
    }
    diff
}

/// Een bestand dat git nog niet kent: elke regel telt als toegevoegd.
pub(super) fn from_new_file(bytes: &[u8]) -> FileDiff {
    let mut diff = FileDiff::default();
    if bytes.iter().take(8000).any(|b| *b == 0) {
        diff.binary = true;
        return diff;
    }
    let shown = &bytes[..bytes.len().min(MAX_BYTES)];
    diff.truncated = bytes.len() > MAX_BYTES;
    for line in String::from_utf8_lossy(shown).lines() {
        diff.push(LineKind::Added, line);
    }
    diff
}

#[cfg(test)]
mod tests;
