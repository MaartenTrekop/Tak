use super::*;

/// The functions work on bytes; these cases are plain text.
fn build_patch(raw: &str, selected: &[usize], reverse: bool) -> Option<String> {
    super::build_patch(raw.as_bytes(), selected, reverse).map(|p| String::from_utf8(p).unwrap())
}

fn new_file_patch(path: &str, content: &str, selected: &[usize]) -> Option<String> {
    super::new_file_patch(path, content.as_bytes(), selected).map(|p| String::from_utf8(p).unwrap())
}

#[test]
fn keeps_line_endings_and_bytes() {
    let raw = b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n caf\xe9\r\n-b\r\n+B\r\n";
    assert_eq!(super::build_patch(raw, &[2, 3], false).unwrap(), raw);
}

#[test]
fn binary_only_from_the_header() {
    assert!(is_binary(
        b"diff --git a/a b/a\nBinary files a/a and b/a differ\n"
    ));
    assert!(!is_binary(
        b"diff --git a/a b/a\n@@ -1 +1 @@\n-x\nBinary files \n"
    ));
}

const RAW: &str = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,4 +1,4 @@\n one\n-two\n+2\n three\n-four\n+4\n";

#[test]
fn only_selected_lines_forward() {
    // Positions: 0 header, 1 one, 2 -two, 3 +2, 4 three, 5 -four, 6 +4
    let p = build_patch(RAW, &[2, 3], false).unwrap();
    assert!(
        p.ends_with("@@ -1,4 +1,4 @@\n one\n-two\n+2\n three\n four\n"),
        "{p}"
    );
    assert!(
        p.starts_with("diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n")
    );
    // Only the new line: the old one stays as context.
    let p = build_patch(RAW, &[6], false).unwrap();
    assert!(p.ends_with(" one\n two\n three\n four\n+4\n"), "{p}");
    assert_eq!(
        build_patch(RAW, &[1, 4], false),
        None,
        "only context is nothing"
    );
}

#[test]
fn reverse_for_unstage_and_discard() {
    // Reverse: unselected + becomes context, unselected - is dropped.
    let p = build_patch(RAW, &[3], true).unwrap();
    assert!(p.ends_with(" one\n+2\n three\n 4\n"), "{p}");
}

#[test]
fn no_newline_at_end() {
    let raw = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n";
    let p = build_patch(raw, &[2], false).unwrap();
    assert!(
        p.ends_with(
            "@@ -1 +1 @@\n old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n"
        ),
        "{p}"
    );
    let p = build_patch(raw, &[1], false).unwrap();
    assert!(
        p.ends_with("@@ -1 +1 @@\n-old\n\\ No newline at end of file\n"),
        "{p}"
    );
}

#[test]
fn new_file_with_part_of_the_lines() {
    let p = new_file_patch("n.txt", "a\nb\nc", &[1, 3]).unwrap();
    assert_eq!(p, "diff --git a/n.txt b/n.txt\nnew file mode 100644\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1,2 @@\n+a\n+c\n\\ No newline at end of file\n");
    assert_eq!(new_file_patch("n.txt", "a\n", &[0]), None);
}
