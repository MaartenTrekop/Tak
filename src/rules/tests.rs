use super::*;

#[test]
fn pattern_with_asterisk() {
    assert!(matches("main", "main"));
    assert!(!matches("main", "main2"));
    assert!(matches("feature/*", "feature/a/b"));
    assert!(!matches("feature/*", "fix/a"));
    assert!(matches("*", "any/thing/at/all"));
    assert!(matches("*-wip", "x-wip"));
    assert!(matches("a*c*e", "abcde"));
    assert!(!matches("a*c*e", "abcd"));
}

fn rule() -> Rule {
    Rule {
        id: "update".into(),
        name: "Update feature branches".into(),
        action: Action::MergeBase,
        pattern: "feature/*".into(),
        base: Some("main".into()),
        trigger: Trigger::AfterFetch,
        enabled: true,
    }
}

#[test]
fn rejects_invalid_rules() {
    assert!(rule().validate().is_ok());
    let check = |edit: fn(&mut Rule), code: &str| {
        let mut r = rule();
        edit(&mut r);
        assert_eq!(r.validate().unwrap_err().code(), code);
    };
    check(|r| r.id = "With Space".into(), "rule_id");
    check(|r| r.name = " ".into(), "rule_name");
    check(|r| r.pattern = "--force".into(), "rule_pattern");
    check(|r| r.pattern = "feature/* ; rm".into(), "rule_pattern");
    check(|r| r.base = None, "rule_base");
    check(|r| r.base = Some("ma*in".into()), "rule_base");
    // Fast-forward does not need a base.
    let mut r = rule();
    r.action = Action::FastForward;
    r.base = None;
    assert!(r.validate().is_ok());
}
