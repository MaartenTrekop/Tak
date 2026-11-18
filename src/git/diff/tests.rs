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
    assert!(parse("diff --git a/x.png b/x.png\nBinary files a/x.png and b/x.png differ\n").binary);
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
