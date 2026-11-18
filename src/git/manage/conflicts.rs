//! Conflicten bekijken en oplossen.

use super::*;

impl Repo {
    // ------------------------------------------------------------- Conflicten oplossen

    /// Een bestand met conflicten, opgedeeld in gewone tekst en conflictblokken.
    pub fn conflict_file(&self, path: &str) -> Result<ConflictFile> {
        check_path(path)?;
        let stages = self.run(&["--literal-pathspecs", "ls-files", "--unmerged", "--", path])?;
        let has = |n: &str| {
            stages
                .lines()
                .any(|l| l.split_whitespace().nth(2) == Some(n))
        };
        let (has_ours, has_theirs) = (has("2"), has("3"));
        let bytes = std::fs::read(self.root().join(path)).unwrap_or_default();
        let segments = if bytes.iter().take(8000).any(|b| *b == 0) {
            Vec::new()
        } else {
            parse_conflicts(&String::from_utf8_lossy(&bytes))
        };
        let has_conflict = segments
            .iter()
            .any(|s| matches!(s, ConflictSegment::Conflict { .. }));
        Ok(ConflictFile {
            path: path.to_string(),
            segments: if has_conflict { segments } else { Vec::new() },
            has_ours,
            has_theirs,
        })
    }

    /// Lost elk conflictblok op met de gekozen kant, schrijft het bestand en markeert het als opgelost.
    pub fn resolve_blocks(&self, path: &str, choices: &[Side]) -> Result<()> {
        let file = self.conflict_file(path)?;
        let blocks = file
            .segments
            .iter()
            .filter(|s| matches!(s, ConflictSegment::Conflict { .. }))
            .count();
        if blocks == 0 || blocks != choices.len() {
            return Err(refused(Refusal::ConflictChoices));
        }
        let mut out = String::new();
        let mut i = 0;
        for seg in &file.segments {
            match seg {
                ConflictSegment::Text(t) => out.push_str(t),
                ConflictSegment::Conflict { ours, theirs, .. } => {
                    match choices[i] {
                        Side::Ours => out.push_str(ours),
                        Side::Theirs => out.push_str(theirs),
                        Side::Both => {
                            out.push_str(ours);
                            out.push_str(theirs);
                        }
                    }
                    i += 1;
                }
            }
        }
        self.resolve_text(path, &out)
    }

    /// Schrijft de opgeloste inhoud en markeert het bestand als opgelost.
    pub fn resolve_text(&self, path: &str, content: &str) -> Result<()> {
        check_path(path)?;
        std::fs::write(self.root().join(path), content).map_err(GitError::Spawn)?;
        self.run(&["--literal-pathspecs", "add", "--", path])?;
        Ok(())
    }

    /// Kiest voor het hele bestand één kant. Bestaat die kant niet (verwijderd), dan
    /// wordt het bestand verwijderd.
    pub fn resolve_side(&self, path: &str, side: Side) -> Result<()> {
        let file = self.conflict_file(path)?;
        let (flag, exists) = match side {
            Side::Ours => ("--ours", file.has_ours),
            Side::Theirs => ("--theirs", file.has_theirs),
            Side::Both => return Err(refused(Refusal::ConflictChoices)),
        };
        if exists {
            self.run(&["--literal-pathspecs", "checkout", flag, "--", path])?;
            self.run(&["--literal-pathspecs", "add", "--", path])?;
        } else {
            self.run(&["--literal-pathspecs", "rm", "--quiet", "--", path])?;
        }
        Ok(())
    }
}

/// Deelt tekst met conflictmarkeringen op. Regeleinden blijven zoals ze waren.
pub(super) fn parse_conflicts(text: &str) -> Vec<ConflictSegment> {
    #[derive(PartialEq)]
    enum Part {
        Text,
        Ours,
        Base,
        Theirs,
    }
    let mut segments = Vec::new();
    let mut text_buf = String::new();
    let (mut ours, mut base, mut theirs) = (String::new(), None::<String>, String::new());
    let mut ours_label = String::new();
    let mut part = Part::Text;
    let marker = |line: &str, m: &str| {
        let body = line.trim_end_matches(['\n', '\r']);
        body == m || body.starts_with(&format!("{m} "))
    };
    for line in text.split_inclusive('\n') {
        match part {
            Part::Text if marker(line, "<<<<<<<") => {
                if !text_buf.is_empty() {
                    segments.push(ConflictSegment::Text(std::mem::take(&mut text_buf)));
                }
                ours_label = line.trim_end_matches(['\n', '\r'])[7..].trim().to_string();
                part = Part::Ours;
            }
            Part::Text => text_buf.push_str(line),
            Part::Ours if marker(line, "|||||||") => {
                base = Some(String::new());
                part = Part::Base;
            }
            Part::Ours | Part::Base if marker(line, "=======") => part = Part::Theirs,
            Part::Ours => ours.push_str(line),
            Part::Base => base.get_or_insert_with(String::new).push_str(line),
            Part::Theirs if marker(line, ">>>>>>>") => {
                let theirs_label = line.trim_end_matches(['\n', '\r'])[7..].trim().to_string();
                segments.push(ConflictSegment::Conflict {
                    ours: std::mem::take(&mut ours),
                    base: base.take(),
                    theirs: std::mem::take(&mut theirs),
                    ours_label: std::mem::take(&mut ours_label),
                    theirs_label,
                });
                part = Part::Text;
            }
            Part::Theirs => theirs.push_str(line),
        }
    }
    // Een onaf blok (geen afsluitende markering) blijft gewone tekst.
    if part != Part::Text {
        text_buf.push_str(&format!("<<<<<<< {ours_label}\n{ours}"));
        if let Some(b) = base {
            text_buf.push_str(&format!("|||||||\n{b}"));
        }
        if part == Part::Theirs {
            text_buf.push_str(&format!("=======\n{theirs}"));
        }
    }
    if !text_buf.is_empty() {
        segments.push(ConflictSegment::Text(text_buf));
    }
    segments
}
