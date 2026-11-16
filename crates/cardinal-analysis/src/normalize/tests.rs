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
    let deps = fds(text);
    assert_eq!(deps.len(), 3);
    assert_eq!(deps[0], Fd::new(["id"], ["name", "email"]));
    assert_eq!(deps[1], Fd::new(["a", "b"], ["c"]));
    assert!(deps[2].lhs.is_empty());
    assert_eq!(format_fds(&deps), "id -> email, name\n{a, b} -> c\n{} -> k");
    assert_eq!(fds(&format_fds(&deps)), deps);
    assert_eq!(deps[1].to_string(), "{a, b} -> c");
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
    let deps = fds("a -> b\nb -> c\n{c, d} -> e");
    assert_eq!(closure(&set(&["a"]), &deps), set(&["a", "b", "c"]));
    let attrs = set(&["a", "b", "c", "d", "e"]);
    assert_eq!(
        candidate_keys(&attrs, &deps).unwrap(),
        vec![set(&["a", "d"])]
    );
    let deps = fds("a -> b\nb -> c\nc -> a");
    assert_eq!(
        candidate_keys(&set(&["a", "b", "c"]), &deps).unwrap(),
        vec![set(&["a"]), set(&["b"]), set(&["c"])]
    );
    let deps = fds("{A, B} -> C\nC -> D\nD -> B\nD -> E");
    let k = candidate_keys(&set(&["A", "B", "C", "D", "E"]), &deps).unwrap();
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
    let count = 16;
    for i in 0..count {
        text.push_str(&format!(
            "{{x{i}, y{i}}} -> z{i}\nz{i} -> x{i}\nz{i} -> y{i}\n"
        ));
    }
    let deps = fds(&text);
    let attrs = attributes_of(&deps);
    let normalize_error = candidate_keys_with_limit(&attrs, &deps, 1000).unwrap_err();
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
    let deps = fds("A -> B, C\nB -> C\nA -> B\n{A, B} -> C");
    assert_eq!(minimal_cover(&deps), fds("A -> B\nB -> C"));
    assert_eq!(
        minimal_cover(&fds("{A, B} -> C\nA -> B")),
        fds("A -> B\nA -> C")
    );
    assert_eq!(merge_lhs(&fds("A -> B\nA -> C")), fds("A -> B, C"));
}

#[test]
fn normal_forms() {
    let deps = fds("{order, product} -> qty\nproduct -> description");
    let report = normal_form(&attributes_of(&deps), &deps).unwrap();
    assert_eq!(report.highest, NormalForm::First);
    assert_eq!(report.violations.len(), 1);
    assert_eq!(report.violations[0].breaks, NormalForm::Second);
    assert_eq!(
        report.violations[0].fd,
        Fd::new(["product"], ["description"])
    );
    assert!(report.violations[0].explanation.contains("2NF"));

    let deps = fds("emp -> name, dept\ndept -> dept_name");
    let report = normal_form(&attributes_of(&deps), &deps).unwrap();
    assert_eq!(report.highest, NormalForm::Second);
    assert_eq!(report.violations.len(), 1);
    assert_eq!(report.violations[0].breaks, NormalForm::Third);
    assert!(report.violations[0].explanation.contains("transitive"));

    let deps = fds("{student, subject} -> teacher\nteacher -> subject");
    let report = normal_form(&attributes_of(&deps), &deps).unwrap();
    assert_eq!(report.highest, NormalForm::Third);
    assert_eq!(
        report.candidate_keys,
        vec![set(&["student", "subject"]), set(&["student", "teacher"])]
    );
    assert_eq!(report.violations.len(), 1);
    assert_eq!(report.violations[0].breaks, NormalForm::Bcnf);
    assert_eq!(report.violations[0].fd, Fd::new(["teacher"], ["subject"]));

    let deps = fds("id -> name, email");
    let report = normal_form(&attributes_of(&deps), &deps).unwrap();
    assert_eq!(report.highest, NormalForm::Bcnf);
    assert!(report.violations.is_empty());

    let deps = fds("{a, b} -> e\na -> c\nc -> d");
    let report = normal_form(&attributes_of(&deps), &deps).unwrap();
    assert_eq!(report.highest, NormalForm::First);
    assert_eq!(report.violations[0].fd, Fd::new(["a"], ["c", "d"]));
    assert!(report
        .violations
        .iter()
        .any(|v| v.breaks == NormalForm::Third && v.fd == Fd::new(["c"], ["d"])));
}

#[test]
fn synthesis_is_lossless_and_preserving() {
    let attrs = set(&["emp", "name", "dept", "dept_name", "project", "hours"]);
    let deps = fds("emp -> name, dept\ndept -> dept_name\n{emp, project} -> hours");
    let rels = synthesize_3nf(&attrs, &deps).unwrap();
    let sets: Vec<Attrs> = rels.iter().map(|r| r.attrs.clone()).collect();
    assert_eq!(
        sets,
        vec![
            set(&["dept", "dept_name"]),
            set(&["dept", "emp", "name"]),
            set(&["hours", "emp", "project"])
        ]
    );
    assert!(is_lossless(&attrs, &sets, &deps));
    for relation in &rels {
        let sub: Vec<Fd> = relation.fds.clone();
        assert!(normal_form(&relation.attrs, &sub).unwrap().highest >= NormalForm::Third);
    }
    let cover = minimal_cover(&deps);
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
    let deps = fds("{student, subject} -> teacher\nteacher -> subject");
    let attrs = attributes_of(&deps);
    let decomposition = decompose_bcnf(&attrs, &deps).unwrap();
    let sets: Vec<Attrs> = decomposition
        .relations
        .iter()
        .map(|r| r.attrs.clone())
        .collect();
    assert_eq!(sets.len(), 2);
    assert!(sets.contains(&set(&["subject", "teacher"])));
    assert!(sets.contains(&set(&["student", "teacher"])));
    assert!(is_lossless(&attrs, &sets, &deps));
    assert_eq!(decomposition.lost, fds("{student, subject} -> teacher"));
    for relation in &decomposition.relations {
        assert_eq!(
            normal_form(&relation.attrs, &relation.fds).unwrap().highest,
            NormalForm::Bcnf
        );
    }

    let deps = fds("emp -> name, dept\ndept -> dept_name");
    let attrs = attributes_of(&deps);
    let decomposition = decompose_bcnf(&attrs, &deps).unwrap();
    assert!(decomposition.lost.is_empty());
    assert_eq!(decomposition.relations.len(), 2);
    assert!(is_lossless(
        &attrs,
        &decomposition
            .relations
            .iter()
            .map(|r| r.attrs.clone())
            .collect::<Vec<_>>(),
        &deps
    ));

    let deps = fds("id -> name");
    let decomposition = decompose_bcnf(&attributes_of(&deps), &deps).unwrap();
    assert_eq!(decomposition.relations.len(), 1);
    assert_eq!(decomposition.relations[0].key, set(&["id"]));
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
    let decomposition = decompose_bcnf(
        &attrs,
        &fds("a -> b
b -> c"),
    )
    .unwrap();
    let sets: Vec<Attrs> = decomposition
        .relations
        .iter()
        .map(|r| r.attrs.clone())
        .collect();
    assert!(is_lossless(&attrs, &sets, &cover));
    for relation in &sets {
        assert_eq!(
            bcnf_violation(relation, &cover, &mut w, DEFAULT_LIMIT).unwrap(),
            None,
            "{relation:?}"
        );
    }
    assert!(decomposition.lost.is_empty());
}

#[test]
fn lossless_check_detects_lossy() {
    let deps = fds("a -> b");
    assert!(!is_lossless(
        &set(&["a", "b", "c"]),
        &[set(&["a", "b"]), set(&["b", "c"])],
        &deps
    ));
    assert!(is_lossless(
        &set(&["a", "b", "c"]),
        &[set(&["a", "b"]), set(&["a", "c"])],
        &deps
    ));
}
