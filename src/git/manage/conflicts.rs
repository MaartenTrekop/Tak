//! Viewing and resolving conflicts.

use crate::git::encoding::Encoding;

use super::*;

impl Repo {
    // ------------------------------------------------------------- Resolving conflicts

    /// A file with conflicts, split into plain text and conflict blocks.
    pub fn conflict_file(&self, path: &str) -> Result<ConflictFile> {
        check_path(path)?;
        let stages = self.run(&["--literal-pathspecs", "ls-files", "--unmerged", "--", path])?;
        let has = |n: &str| {
            stages
                .lines()
                .any(|l| l.split_whitespace().nth(2) == Some(n))
        };
        let (has_ours, has_theirs) = (has("2"), has("3"));
        let versions = self.stage_versions(path, [has("1"), has_ours, has_theirs])?;
        let encoding = Encoding::of(&present(&versions));
        let bytes = std::fs::read(self.root().join(path)).unwrap_or_default();
        let segments = match encoding {
            Some(e) if !bytes.iter().take(8000).any(|b| *b == 0) => {
                parse_conflicts(&e.decode(&bytes))
            }
            _ => Vec::new(),
        };
        let has_conflict = segments
            .iter()
            .any(|s| matches!(s, ConflictSegment::Conflict { .. }));
        let three_way = match encoding {
            Some(e) if has_ours && has_theirs => aligned(&versions, e),
            _ => None,
        };
        let binary = present(&versions).iter().any(|v| v.contains(&0));
        Ok(ConflictFile {
            path: path.to_string(),
            segments: if has_conflict { segments } else { Vec::new() },
            three_way,
            has_ours,
            has_theirs,
            mixed_encoding: encoding.is_none() && !binary,
        })
    }

    /// The versions in the index: base (stage 1), ours (2) and theirs (3), as bytes.
    fn stage_versions(&self, path: &str, has: [bool; 3]) -> Result<[Option<Vec<u8>>; 3]> {
        let mut versions = [None, None, None];
        for (i, version) in versions.iter_mut().enumerate() {
            if has[i] {
                *version = Some(self.run_bytes(&["show", &format!(":{}:{path}", i + 1)])?);
            }
        }
        Ok(versions)
    }

    /// The encoding to write the resolved file in: that of the versions in conflict.
    fn conflict_encoding(&self, path: &str) -> Result<Encoding> {
        let stages = self.run(&["--literal-pathspecs", "ls-files", "--unmerged", "--", path])?;
        let has = ["1", "2", "3"].map(|n| {
            stages
                .lines()
                .any(|l| l.split_whitespace().nth(2) == Some(n))
        });
        let versions = self.stage_versions(path, has)?;
        Encoding::of(&present(&versions))
            .ok_or_else(|| refused(Refusal::Encoding(path.to_string())))
    }

    /// Resolves every conflict block with the chosen side, writes the file and marks it as resolved.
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

    /// Writes the resolved content, in the encoding the file already has, and marks the
    /// file as resolved.
    pub fn resolve_text(&self, path: &str, content: &str) -> Result<()> {
        check_path(path)?;
        let bytes = self
            .conflict_encoding(path)?
            .encode(content)
            .ok_or_else(|| refused(Refusal::Encoding(path.to_string())))?;
        std::fs::write(self.root().join(path), bytes).map_err(GitError::Spawn)?;
        self.run(&["--literal-pathspecs", "add", "--", path])?;
        Ok(())
    }

    /// Picks one side for the whole file. If that side does not exist (deleted), the
    /// file is deleted.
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

fn present(versions: &[Option<Vec<u8>>; 3]) -> Vec<&[u8]> {
    versions.iter().flatten().map(Vec::as_slice).collect()
}

/// The three versions lined up. Without a base (added on both sides) the base is empty.
/// `None` for binary files.
fn aligned(versions: &[Option<Vec<u8>>; 3], encoding: Encoding) -> Option<Vec<ThreeWayPart>> {
    if present(versions).iter().any(|v| v.contains(&0)) {
        return None;
    }
    let [base, ours, theirs] = versions
        .each_ref()
        .map(|v| lines(&encoding.decode(v.as_deref().unwrap_or_default())));
    Some(three_way(&base, &ours, &theirs))
}

fn lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_string).collect()
}

/// A changed stretch: base lines `a0..a1` became `b0..b1` on one side.
#[derive(Clone, Copy)]
struct Hunk {
    a0: usize,
    a1: usize,
    b0: usize,
    b1: usize,
    theirs: bool,
}

impl Hunk {
    fn delta(&self) -> isize {
        (self.b1 - self.b0) as isize - (self.a1 - self.a0) as isize
    }
}

fn hunks(base: &[String], other: &[String], theirs: bool) -> Vec<Hunk> {
    let mut out: Vec<Hunk> = Vec::new();
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, base, other) {
        let (tag, a, b) = op.as_tag_tuple();
        if tag == similar::DiffTag::Equal {
            continue;
        }
        match out.last_mut() {
            Some(h) if h.a1 == a.start && h.b1 == b.start => {
                h.a1 = a.end;
                h.b1 = b.end;
            }
            _ => out.push(Hunk {
                a0: a.start,
                a1: a.end,
                b0: b.start,
                b1: b.end,
                theirs,
            }),
        }
    }
    out
}

/// A three-way merge in the manner of diff3: changes of one side are taken over,
/// changes of both sides that touch or overlap become a conflict (unless they are
/// the same).
pub(super) fn three_way(base: &[String], ours: &[String], theirs: &[String]) -> Vec<ThreeWayPart> {
    let mut all = hunks(base, ours, false);
    all.extend(hunks(base, theirs, true));
    all.sort_by_key(|h| (h.a0, h.a1));
    let shift = |x: usize, d: isize| (x as isize + d) as usize;
    let mut parts = Vec::new();
    let (mut pos, mut d_ours, mut d_theirs) = (0usize, 0isize, 0isize);
    let mut i = 0;
    while i < all.len() {
        let (lo, mut hi) = (all[i].a0, all[i].a1);
        let mut j = i + 1;
        while j < all.len() && all[j].a0 <= hi {
            hi = hi.max(all[j].a1);
            j += 1;
        }
        let group = &all[i..j];
        if lo > pos {
            parts.push(ThreeWayPart::Same(base[pos..lo].to_vec()));
        }
        let sum = |t: bool| {
            group
                .iter()
                .filter(|h| h.theirs == t)
                .map(Hunk::delta)
                .sum::<isize>()
        };
        let (g_ours, g_theirs) = (sum(false), sum(true));
        let in_ours = group.iter().any(|h| !h.theirs);
        let in_theirs = group.iter().any(|h| h.theirs);
        let o = ours[shift(lo, d_ours)..shift(hi, d_ours + g_ours)].to_vec();
        let t = theirs[shift(lo, d_theirs)..shift(hi, d_theirs + g_theirs)].to_vec();
        let b = base[lo..hi].to_vec();
        parts.push(match (in_ours, in_theirs) {
            (true, false) => ThreeWayPart::Auto {
                from: Origin::Ours,
                base: b,
                lines: o,
            },
            (false, true) => ThreeWayPart::Auto {
                from: Origin::Theirs,
                base: b,
                lines: t,
            },
            _ if o == t => ThreeWayPart::Auto {
                from: Origin::Both,
                base: b,
                lines: o,
            },
            _ => ThreeWayPart::Conflict {
                base: b,
                ours: o,
                theirs: t,
            },
        });
        d_ours += g_ours;
        d_theirs += g_theirs;
        pos = hi;
        i = j;
    }
    if pos < base.len() {
        parts.push(ThreeWayPart::Same(base[pos..].to_vec()));
    }
    parts
}

/// Splits text with conflict markers. Line endings stay as they were.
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
    // An unfinished block (no closing marker) stays plain text.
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
