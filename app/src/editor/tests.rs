use super::vscode_url;

#[test]
fn unix_path() {
    assert_eq!(
        vscode_url("/home/maarten/tak"),
        "vscode://file/home/maarten/tak"
    );
}

#[test]
fn windows_path() {
    assert_eq!(
        vscode_url(r"C:\Users\Maarten\repos\tak"),
        "vscode://file/C:/Users/Maarten/repos/tak"
    );
    assert_eq!(vscode_url(r"\\?\C:\work\tak"), "vscode://file/C:/work/tak");
}

#[test]
fn encodes_everything_unusual() {
    assert_eq!(
        vscode_url("/tmp/my repo#1?&é"),
        "vscode://file/tmp/my%20repo%231%3F%26%C3%A9"
    );
}
