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
mod tests {
    use super::*;

    #[test]
    fn leest_blokken_en_telt_regels() {
        let out = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,4 @@ fn x()\n regel\n-oud\n+nieuw\n+extra\n\\ No newline at end of file\n";
        let d = parse(out);
        assert_eq!((d.added, d.removed), (2, 1));
        assert_eq!(d.lines.len(), 5);
        assert_eq!(d.lines[0].kind, LineKind::Hunk);
        assert_eq!(
            d.lines[1],
            DiffLine {
                kind: LineKind::Context,
                text: "regel".into()
            }
        );
        assert_eq!(
            d.lines[2],
            DiffLine {
                kind: LineKind::Removed,
                text: "oud".into()
            }
        );
        assert!(!d.binary && !d.truncated);
    }

    #[test]
    fn regels_in_de_kop_tellen_niet_mee() {
        // "--- a/a.rs" en "+++ b/a.rs" staan vóór het eerste blok en zijn geen wijzigingen.
        let d = parse("--- a/a.rs\n+++ b/a.rs\n");
        assert_eq!((d.added, d.removed, d.lines.len()), (0, 0, 0));
    }

    #[test]
    fn herkent_binair_en_leest_nieuw_bestand() {
        assert!(
            parse("diff --git a/x.png b/x.png\nBinary files a/x.png and b/x.png differ\n").binary
        );
        assert!(from_new_file(b"PNG\0\0").binary);
        let d = from_new_file(b"een\ntwee\n");
        assert_eq!(d.added, 2);
        assert_eq!(d.lines[1].text, "twee");
    }

    #[test]
    fn lang_voorbeeld_wordt_ingekort_maar_telt_door() {
        let body: String = (0..2500).map(|i| format!("+r{i}\n")).collect();
        let d = parse(&format!("@@ -0,0 +1,2500 @@\n{body}"));
        assert_eq!(d.added, 2500);
        assert_eq!(d.lines.len(), MAX_LINES);
        assert!(d.truncated);
    }
}
