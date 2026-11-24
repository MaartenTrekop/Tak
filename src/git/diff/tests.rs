use super::*;

#[test]
fn reads_hunks_and_counts_lines() {
    let out = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,4 @@ fn x()\n line\n-old\n+new\n+extra\n\\ No newline at end of file\n";
    let d = parse(out);
    assert_eq!((d.added, d.removed), (2, 1));
    assert_eq!(d.lines.len(), 5);
    assert_eq!(d.lines[0].kind, LineKind::Hunk);
    assert_eq!(
        d.lines[1],
        DiffLine {
            kind: LineKind::Context,
            text: "line".into()
        }
    );
    assert_eq!(
        d.lines[2],
        DiffLine {
            kind: LineKind::Removed,
            text: "old".into()
        }
    );
    assert!(!d.binary && !d.truncated);
}

#[test]
fn header_lines_do_not_count() {
    // "--- a/a.rs" and "+++ b/a.rs" come before the first hunk and are not changes.
    let d = parse("--- a/a.rs\n+++ b/a.rs\n");
    assert_eq!((d.added, d.removed, d.lines.len()), (0, 0, 0));
}

#[test]
fn detects_binary_and_reads_new_file() {
    assert!(parse("diff --git a/x.png b/x.png\nBinary files a/x.png and b/x.png differ\n").binary);
    assert!(from_new_file(b"PNG\0\0").binary);
    let d = from_new_file(b"one\ntwo\n");
    assert_eq!(d.added, 2);
    assert_eq!(d.lines[1].text, "two");
}

#[test]
fn long_preview_is_truncated_but_keeps_counting() {
    let body: String = (0..2500).map(|i| format!("+r{i}\n")).collect();
    let d = parse(&format!("@@ -0,0 +1,2500 @@\n{body}"));
    assert_eq!(d.added, 2500);
    assert_eq!(d.lines.len(), MAX_LINES);
    assert!(d.truncated);
}
