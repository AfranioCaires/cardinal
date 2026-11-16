//! Tests for the normalization algorithms.

use super::decomposition::{bcnf_violation, preserved};
use super::*;

fn set(v: &[&str]) -> Attrs {
    v.iter().map(|x| x.to_string()).collect()
}
fn fds(text: &str) -> Vec<Fd> {
    parse_fds(text).unwrap()
}

#[test]
fn parse_and_print_roundtrip() {
    let text = "# example\nid -> name, email\n{a, b} → c\n\n// comment\n{} -> k";
    let f = fds(text);
    assert_eq!(f.len(), 3);
    assert_eq!(f[0], Fd::new(["id"], ["name", "email"]));
    assert_eq!(f[1], Fd::new(["a", "b"], ["c"]));
    assert!(f[2].lhs.is_empty());
    assert_eq!(format_fds(&f), "id -> email, name\n{a, b} -> c\n{} -> k");
    assert_eq!(fds(&format_fds(&f)), f);
    assert_eq!(f[1].to_string(), "{a, b} -> c");
}

#[test]
fn parse_errors_have_line_numbers() {
    let normalize_error = parse("a -> b\n\nc d").unwrap_err();
    assert!(
        matches!(normalize_error, NormalizeError::Parse { line: 3, .. }),
        "{normalize_error}"
    );
    assert!(normalize_error.to_string().starts_with("Line 3:"));
    assert!(matches!(
        parse("a -> b -> c").unwrap_err(),
        NormalizeError::Parse { line: 1, .. }
    ));
    assert!(matches!(
        parse("a ->").unwrap_err(),
        NormalizeError::Parse { line: 1, .. }
    ));
    assert!(matches!(
        parse(" -> a").unwrap_err(),
        NormalizeError::Parse { line: 1, .. }
    ));
    assert!(matches!(
        parse("{a, b -> c").unwrap_err(),
        NormalizeError::Parse { line: 1, .. }
    ));
    assert!(matches!(
        parse("a, , b -> c").unwrap_err(),
        NormalizeError::Parse { line: 1, .. }
    ));
    assert!(matches!(
        parse("R(a, b)\na -> z").unwrap_err(),
        NormalizeError::Parse { line: 2, .. }
    ));
    let schema = parse("Student(emp, name, course)\nemp -> name").unwrap();
    assert_eq!(schema.name.as_deref(), Some("Student"));
    assert_eq!(schema.attrs, set(&["emp", "name", "course"]));
}

#[test]
fn closure_and_keys() {
    let f = fds("a -> b\nb -> c\n{c, d} -> e");
    assert_eq!(closure(&set(&["a"]), &f), set(&["a", "b", "c"]));
    let attrs = set(&["a", "b", "c", "d", "e"]);
    assert_eq!(candidate_keys(&attrs, &f).unwrap(), vec![set(&["a", "d"])]);
    let f = fds("a -> b\nb -> c\nc -> a");
    assert_eq!(
        candidate_keys(&set(&["a", "b", "c"]), &f).unwrap(),
        vec![set(&["a"]), set(&["b"]), set(&["c"])]
    );
    let f = fds("{A, B} -> C\nC -> D\nD -> B\nD -> E");
    let k = candidate_keys(&set(&["A", "B", "C", "D", "E"]), &f).unwrap();
    assert_eq!(
        k,
        vec![set(&["A", "B"]), set(&["A", "C"]), set(&["A", "D"])]
    );
    assert_eq!(
        candidate_keys(&set(&["x", "y"]), &[]).unwrap(),
        vec![set(&["x", "y"])]
    );
    assert!(matches!(
        candidate_keys(&set(&["a"]), &fds("a -> z")),
        Err(NormalizeError::UnknownAttribute { .. })
    ));
}

#[test]
fn key_search_is_bounded() {
    let mut text = String::new();
    let n = 16;
    for i in 0..n {
        text.push_str(&format!(
            "{{x{i}, y{i}}} -> z{i}\nz{i} -> x{i}\nz{i} -> y{i}\n"
        ));
    }
    let f = fds(&text);
    let attrs = attributes_of(&f);
    let normalize_error = candidate_keys_with_limit(&attrs, &f, 1000).unwrap_err();
    assert_eq!(
        normalize_error,
        NormalizeError::LimitExceeded { limit: 1000 }
    );
    assert!(normalize_error.to_string().contains("limit"));
    let mut small = String::new();
    for i in 0..3 {
        small.push_str(&format!(
            "{{x{i}, y{i}}} -> z{i}
z{i} -> x{i}
z{i} -> y{i}
"
        ));
    }
    let f3 = fds(&small);
    let k = candidate_keys(&attributes_of(&f3), &f3).unwrap();
    assert_eq!(k.len(), 8);
    assert_eq!(k[0], set(&["z0", "z1", "z2"]));
}

#[test]
fn minimal_cover_textbook() {
    let f = fds("A -> B, C\nB -> C\nA -> B\n{A, B} -> C");
    assert_eq!(minimal_cover(&f), fds("A -> B\nB -> C"));
    assert_eq!(
        minimal_cover(&fds("{A, B} -> C\nA -> B")),
        fds("A -> B\nA -> C")
    );
    assert_eq!(merge_lhs(&fds("A -> B\nA -> C")), fds("A -> B, C"));
}

#[test]
fn normal_forms() {
    let f = fds("{order, product} -> qty\nproduct -> description");
    let r = normal_form(&attributes_of(&f), &f).unwrap();
    assert_eq!(r.highest, NormalForm::First);
    assert_eq!(r.violations.len(), 1);
    assert_eq!(r.violations[0].breaks, NormalForm::Second);
    assert_eq!(r.violations[0].fd, Fd::new(["product"], ["description"]));
    assert!(r.violations[0].explanation.contains("2NF"));

    let f = fds("emp -> name, dept\ndept -> dept_name");
    let r = normal_form(&attributes_of(&f), &f).unwrap();
    assert_eq!(r.highest, NormalForm::Second);
    assert_eq!(r.violations.len(), 1);
    assert_eq!(r.violations[0].breaks, NormalForm::Third);
    assert!(r.violations[0].explanation.contains("transitive"));

    let f = fds("{student, subject} -> teacher\nteacher -> subject");
    let r = normal_form(&attributes_of(&f), &f).unwrap();
    assert_eq!(r.highest, NormalForm::Third);
    assert_eq!(
        r.candidate_keys,
        vec![set(&["student", "subject"]), set(&["student", "teacher"])]
    );
    assert_eq!(r.violations.len(), 1);
    assert_eq!(r.violations[0].breaks, NormalForm::Bcnf);
    assert_eq!(r.violations[0].fd, Fd::new(["teacher"], ["subject"]));

    let f = fds("id -> name, email");
    let r = normal_form(&attributes_of(&f), &f).unwrap();
    assert_eq!(r.highest, NormalForm::Bcnf);
    assert!(r.violations.is_empty());

    let f = fds("{a, b} -> e\na -> c\nc -> d");
    let r = normal_form(&attributes_of(&f), &f).unwrap();
    assert_eq!(r.highest, NormalForm::First);
    assert_eq!(r.violations[0].fd, Fd::new(["a"], ["c", "d"]));
    assert!(r
        .violations
        .iter()
        .any(|v| v.breaks == NormalForm::Third && v.fd == Fd::new(["c"], ["d"])));
}

#[test]
fn synthesis_is_lossless_and_preserving() {
    let attrs = set(&["emp", "name", "dept", "dept_name", "project", "hours"]);
    let f = fds("emp -> name, dept\ndept -> dept_name\n{emp, project} -> hours");
    let rels = synthesize_3nf(&attrs, &f).unwrap();
    let sets: Vec<Attrs> = rels.iter().map(|r| r.attrs.clone()).collect();
    assert_eq!(
        sets,
        vec![
            set(&["dept", "dept_name"]),
            set(&["dept", "emp", "name"]),
            set(&["hours", "emp", "project"])
        ]
    );
    assert!(is_lossless(&attrs, &sets, &f));
    for r in &rels {
        let sub: Vec<Fd> = r.fds.clone();
        assert!(normal_form(&r.attrs, &sub).unwrap().highest >= NormalForm::Third);
    }
    let cover = minimal_cover(&f);
    assert!(cover.iter().all(|d| preserved(d, &sets, &cover)));

    let attrs = set(&["a", "b", "c"]);
    let rels = synthesize_3nf(&attrs, &fds("a -> b")).unwrap();
    assert_eq!(rels.len(), 2);
    assert!(rels.iter().any(|r| r.attrs == set(&["a", "c"])));
    assert!(is_lossless(
        &attrs,
        &rels.iter().map(|r| r.attrs.clone()).collect::<Vec<_>>(),
        &fds("a -> b")
    ));
}

#[test]
fn bcnf_decomposition_reports_lost_dependency() {
    let f = fds("{student, subject} -> teacher\nteacher -> subject");
    let attrs = attributes_of(&f);
    let d = decompose_bcnf(&attrs, &f).unwrap();
    let sets: Vec<Attrs> = d.relations.iter().map(|r| r.attrs.clone()).collect();
    assert_eq!(sets.len(), 2);
    assert!(sets.contains(&set(&["subject", "teacher"])));
    assert!(sets.contains(&set(&["student", "teacher"])));
    assert!(is_lossless(&attrs, &sets, &f));
    assert_eq!(d.lost, fds("{student, subject} -> teacher"));
    for r in &d.relations {
        assert_eq!(
            normal_form(&r.attrs, &r.fds).unwrap().highest,
            NormalForm::Bcnf
        );
    }

    let f = fds("emp -> name, dept\ndept -> dept_name");
    let attrs = attributes_of(&f);
    let d = decompose_bcnf(&attrs, &f).unwrap();
    assert!(d.lost.is_empty());
    assert_eq!(d.relations.len(), 2);
    assert!(is_lossless(
        &attrs,
        &d.relations
            .iter()
            .map(|r| r.attrs.clone())
            .collect::<Vec<_>>(),
        &f
    ));

    let f = fds("id -> name");
    let d = decompose_bcnf(&attributes_of(&f), &f).unwrap();
    assert_eq!(d.relations.len(), 1);
    assert_eq!(d.relations[0].key, set(&["id"]));
}

#[test]
fn bcnf_finds_violations_only_visible_in_projection() {
    let cover = minimal_cover(&fds("a -> b
b -> c"));
    let mut w = 0;
    assert_eq!(
        bcnf_violation(&set(&["a", "c", "d"]), &cover, &mut w, DEFAULT_LIMIT).unwrap(),
        Some(set(&["a"]))
    );
    let attrs = set(&["a", "b", "c", "d"]);
    let d = decompose_bcnf(
        &attrs,
        &fds("a -> b
b -> c"),
    )
    .unwrap();
    let sets: Vec<Attrs> = d.relations.iter().map(|r| r.attrs.clone()).collect();
    assert!(is_lossless(&attrs, &sets, &cover));
    for r in &sets {
        assert_eq!(
            bcnf_violation(r, &cover, &mut w, DEFAULT_LIMIT).unwrap(),
            None,
            "{r:?}"
        );
    }
    assert!(d.lost.is_empty());
}

#[test]
fn lossless_check_detects_lossy() {
    let f = fds("a -> b");
    assert!(!is_lossless(
        &set(&["a", "b", "c"]),
        &[set(&["a", "b"]), set(&["b", "c"])],
        &f
    ));
    assert!(is_lossless(
        &set(&["a", "b", "c"]),
        &[set(&["a", "b"]), set(&["a", "c"])],
        &f
    ));
}
