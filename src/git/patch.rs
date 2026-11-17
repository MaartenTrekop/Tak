//! Stagen, unstagen en weggooien per regel of per blok.
//!
//! Het scherm toont een diff (niet gestaged of gestaged) en stuurt de nummers van de
//! gekozen regels terug; die nummers zijn de posities in `FileDiff::lines`. Hier wordt
//! daaruit een patch gemaakt die alleen die regels raakt, en `git apply` past hem toe.

use super::diff::{self, FileDiff};
use super::inspect::check_path;
use super::{run_input, ChangeKind, GitError, Refusal, Repo, Result};

fn refused(reason: Refusal) -> GitError {
    GitError::Refused(reason)
}

/// Bouwt een patch uit de ruwe diff van één bestand met alleen de gekozen regels.
///
/// `selected` zijn posities zoals `diff::parse` ze telt (kop, `+`, `-` en contextregels).
/// Vooruit (`reverse == false`): niet gekozen `-` worden context, niet gekozen `+` vallen weg.
/// Achteruit (voor `git apply -R`): niet gekozen `+` worden context, niet gekozen `-` vallen weg.
/// Geeft `None` als er geen gekozen wijziging in zit.
pub(super) fn build_patch(raw: &str, selected: &[usize], reverse: bool) -> Option<String> {
    let mut header = String::new();
    let mut out = String::new();
    let mut hunk: Vec<String> = Vec::new();
    let mut hunk_head = String::new();
    let mut hunk_used = false;
    let mut in_hunk = false;
    let mut index = 0usize;
    let mut last_kept = false;
    let mut any = false;

    let flush = |head: &str, lines: &mut Vec<String>, used: &mut bool, out: &mut String| {
        if *used {
            out.push_str(head);
            out.push('\n');
            for l in lines.iter() {
                out.push_str(l);
                out.push('\n');
            }
        }
        lines.clear();
        *used = false;
    };

    for line in raw.lines() {
        if line.starts_with("diff --git ") {
            // Eén bestand per patch; een tweede bestand hoort er niet bij.
            if in_hunk || !header.is_empty() {
                break;
            }
            header.push_str(line);
            header.push('\n');
            continue;
        }
        if line.starts_with("@@") {
            flush(&hunk_head, &mut hunk, &mut hunk_used, &mut out);
            hunk_head = line.to_string();
            in_hunk = true;
            index += 1;
            continue;
        }
        if !in_hunk {
            header.push_str(line);
            header.push('\n');
            continue;
        }
        if line.starts_with('\\') {
            // "\ No newline at end of file" hoort bij de regel ervoor.
            if last_kept {
                hunk.push(line.to_string());
            }
            continue;
        }
        let (sign, text) = line.split_at(line.len().min(1));
        let picked = selected.contains(&index);
        index += 1;
        let kept = match (sign, picked, reverse) {
            (" ", _, _) => Some(format!(" {text}")),
            ("-", true, _) | ("+", true, _) => {
                hunk_used = true;
                any = true;
                Some(format!("{sign}{text}"))
            }
            ("-", false, false) | ("+", false, true) => Some(format!(" {text}")),
            ("-", false, true) | ("+", false, false) => None,
            _ => Some(line.to_string()),
        };
        last_kept = kept.is_some();
        if let Some(l) = kept {
            hunk.push(l);
        }
    }
    flush(&hunk_head, &mut hunk, &mut hunk_used, &mut out);
    if !any {
        return None;
    }
    Some(format!("{header}{out}"))
}

/// Een patch die een nieuw bestand toevoegt met alleen de gekozen regels.
fn new_file_patch(path: &str, content: &str, selected: &[usize]) -> Option<String> {
    let mut body = String::new();
    let mut n = 0;
    // Positie 0 is de kop die het scherm voor een nieuw bestand toont.
    for (i, line) in content.split_inclusive('\n').enumerate() {
        if !selected.contains(&(i + 1)) {
            continue;
        }
        n += 1;
        body.push('+');
        body.push_str(line.trim_end_matches('\n'));
        body.push('\n');
        if !line.ends_with('\n') {
            body.push_str("\\ No newline at end of file\n");
        }
    }
    if n == 0 {
        return None;
    }
    Some(format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{n} @@\n{body}"
    ))
}

impl Repo {
    fn is_untracked(&self, path: &str) -> Result<bool> {
        Ok(self.status()?.changes.iter().any(|c| {
            c.path == path && c.staged.is_none() && c.unstaged == Some(ChangeKind::Untracked)
        }))
    }

    fn raw_diff(&self, path: &str, staged: bool) -> Result<String> {
        let mut args = vec![
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
        ];
        if staged {
            args.push("--cached");
        }
        args.extend(["--", path]);
        self.run(&args)
    }

    /// De wijzigingen in één bestand: nog niet gestaged (werkmap tegen index) of gestaged
    /// (index tegen HEAD). De regelnummers hiervan gaan terug naar `stage_lines` en co.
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
        Ok(diff::parse(&self.raw_diff(path, staged)?))
    }

    fn apply(&self, patch: &str, cached: bool, reverse: bool) -> Result<()> {
        let mut args = vec!["apply", "--recount", "--whitespace=nowarn"];
        if cached {
            args.push("--cached");
        }
        if reverse {
            args.push("-R");
        }
        args.push("-");
        run_input(self.root(), &args, patch.as_bytes())?;
        Ok(())
    }

    fn check_partial(&self, path: &str, staged: bool) -> Result<String> {
        check_path(path)?;
        let raw = self.raw_diff(path, staged)?;
        if raw.contains("\nBinary files ")
            || raw.starts_with("Binary files ")
            || raw.contains("\nGIT binary patch")
        {
            return Err(refused(Refusal::PartialNotPossible(path.to_string())));
        }
        Ok(raw)
    }

    /// Staget alleen de gekozen regels uit de diff "niet gestaged".
    pub fn stage_lines(&self, path: &str, lines: &[usize]) -> Result<()> {
        check_path(path)?;
        if self.is_untracked(path)? {
            let bytes = std::fs::read(self.root().join(path)).map_err(GitError::Spawn)?;
            if bytes.iter().take(8000).any(|b| *b == 0) {
                return Err(refused(Refusal::PartialNotPossible(path.to_string())));
            }
            let patch = new_file_patch(path, &String::from_utf8_lossy(&bytes), lines)
                .ok_or_else(|| refused(Refusal::NothingSelected))?;
            return self.apply(&patch, true, false);
        }
        let raw = self.check_partial(path, false)?;
        let patch =
            build_patch(&raw, lines, false).ok_or_else(|| refused(Refusal::NothingSelected))?;
        self.apply(&patch, true, false)
    }

    /// Haalt alleen de gekozen regels uit de index (diff "gestaged").
    pub fn unstage_lines(&self, path: &str, lines: &[usize]) -> Result<()> {
        let raw = self.check_partial(path, true)?;
        let patch =
            build_patch(&raw, lines, true).ok_or_else(|| refused(Refusal::NothingSelected))?;
        self.apply(&patch, true, true)
    }

    /// Gooit de gekozen regels uit de werkmap weg (diff "niet gestaged"). Eerst gaat een
    /// kopie van de werkmap naar de opzijgezette wijzigingen.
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
mod tests {
    use super::*;

    const RAW: &str = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,4 +1,4 @@\n een\n-twee\n+2\n drie\n-vier\n+4\n";

    #[test]
    fn alleen_de_gekozen_regels_vooruit() {
        // Posities: 0 kop, 1 een, 2 -twee, 3 +2, 4 drie, 5 -vier, 6 +4
        let p = build_patch(RAW, &[2, 3], false).unwrap();
        assert!(
            p.ends_with("@@ -1,4 +1,4 @@\n een\n-twee\n+2\n drie\n vier\n"),
            "{p}"
        );
        assert!(p.starts_with(
            "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n"
        ));
        // Alleen de nieuwe regel: de oude blijft als context staan.
        let p = build_patch(RAW, &[6], false).unwrap();
        assert!(p.ends_with(" een\n twee\n drie\n vier\n+4\n"), "{p}");
        assert_eq!(
            build_patch(RAW, &[1, 4], false),
            None,
            "alleen context is niets"
        );
    }

    #[test]
    fn achteruit_voor_unstagen_en_weggooien() {
        // Achteruit: niet gekozen + wordt context, niet gekozen - valt weg.
        let p = build_patch(RAW, &[3], true).unwrap();
        assert!(p.ends_with(" een\n+2\n drie\n 4\n"), "{p}");
    }

    #[test]
    fn geen_nieuwe_regel_aan_het_eind() {
        let raw = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-oud\n\\ No newline at end of file\n+nieuw\n\\ No newline at end of file\n";
        let p = build_patch(raw, &[2], false).unwrap();
        assert!(p.ends_with("@@ -1 +1 @@\n oud\n\\ No newline at end of file\n+nieuw\n\\ No newline at end of file\n"), "{p}");
        let p = build_patch(raw, &[1], false).unwrap();
        assert!(
            p.ends_with("@@ -1 +1 @@\n-oud\n\\ No newline at end of file\n"),
            "{p}"
        );
    }

    #[test]
    fn nieuw_bestand_met_een_deel_van_de_regels() {
        let p = new_file_patch("n.txt", "a\nb\nc", &[1, 3]).unwrap();
        assert_eq!(p, "diff --git a/n.txt b/n.txt\nnew file mode 100644\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1,2 @@\n+a\n+c\n\\ No newline at end of file\n");
        assert_eq!(new_file_patch("n.txt", "a\n", &[0]), None);
    }
}
