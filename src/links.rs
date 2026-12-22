//! The page on which a new pull request is made, for the branch that was just pushed. It is
//! filled in by the address alone, so Tak needs no token that may write.

use crate::azure;
use crate::github;

/// Percent-encodes everything but letters, digits and `-._~`, and slashes if `keep_slash`.
fn encoded(text: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || (keep_slash && b == b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The page for a new pull request from `branch` into `base` (or the default branch if that
/// is not known), for a remote on GitHub or Azure DevOps. `None` for any other server.
pub fn new_pull_request(remote_url: &str, branch: &str, base: Option<&str>) -> Option<String> {
    if let Some(repo) = github::repo_from_remote(remote_url) {
        let head = encoded(branch, true);
        let range = match base {
            Some(base) => format!("{}...{head}", encoded(base, true)),
            None => head,
        };
        return Some(format!(
            "https://github.com/{}/{}/compare/{range}?expand=1",
            repo.owner, repo.name
        ));
    }
    let (org, project, name) = azure::repo_key(remote_url)?;
    let target = base
        .map(|b| format!("&targetRef={}", encoded(b, false)))
        .unwrap_or_default();
    Some(format!(
        "https://dev.azure.com/{}/{}/_git/{}/pullrequestcreate?sourceRef={}{target}",
        encoded(&org, false),
        encoded(&project, false),
        encoded(&name, false),
        encoded(branch, false),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_and_azure_devops() {
        for url in ["git@github.com:me/app.git", "https://github.com/me/app"] {
            assert_eq!(
                new_pull_request(url, "feature/a#1", Some("main")).unwrap(),
                "https://github.com/me/app/compare/main...feature/a%231?expand=1"
            );
        }
        assert_eq!(
            new_pull_request("git@github.com:me/app.git", "x", None).unwrap(),
            "https://github.com/me/app/compare/x?expand=1"
        );
        for url in [
            "https://contoso@dev.azure.com/contoso/My%20Shop/_git/api",
            "git@ssh.dev.azure.com:v3/contoso/My%20Shop/api",
        ] {
            assert_eq!(
                new_pull_request(url, "feature/a&b", Some("main")).unwrap(),
                "https://dev.azure.com/contoso/my%20shop/_git/api/pullrequestcreate?sourceRef=feature%2Fa%26b&targetRef=main"
            );
        }
        assert_eq!(
            new_pull_request("https://example.invalid/a/b.git", "x", None),
            None
        );
    }
}
