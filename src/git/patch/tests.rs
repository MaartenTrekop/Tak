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
    assert!(
        p.starts_with("diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n")
    );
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
