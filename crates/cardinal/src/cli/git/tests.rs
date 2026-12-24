use super::*;

/// A file of `tests/fixtures/git`. `base` has the tables Student and Course; `ours` adds a field to Student;
/// `theirs` renames Course and adds Teacher; the `renamed_*` pair gives Student two different names; `new` adds
/// Teacher, removes Course and changes Student's fields.
fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/git")
        .join(format!("{name}.cardinal"))
        .to_string_lossy()
        .into_owned()
}

/// A folder of the test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cardinal-git-{name}-{}", process::id()));
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("create");
    folder
}

/// Copies `ours` the way git hands it to a driver, merges over it and returns the result of the command and the file.
fn merge(name: &str, base: &str, ours: &str, theirs: &str) -> (Result<Output, Failure>, Project) {
    let folder = folder(name);
    let current = folder.join(".merge_file_a").to_string_lossy().into_owned();
    std::fs::copy(fixture(ours), &current).expect("copy");
    let outcome = merge_driver(&fixture(base), &current, &fixture(theirs), None, false);
    let merged = read_project(&current, false).expect("the result is a project");
    std::fs::remove_dir_all(&folder).ok();
    (outcome, merged)
}

#[test]
fn a_clean_merge_keeps_both_sides_and_succeeds() {
    let (outcome, merged) = merge("clean", "base", "ours", "theirs");
    assert!(outcome.is_ok());
    let diagram = &merged.models[0].diagram;
    let names: Vec<&str> = diagram.elements.iter().map(|e| e.text.as_str()).collect();
    assert_eq!(names, ["Student", "Subject", "Teacher"]);
    assert!(matches!(&diagram.elements[0].kind, ElementKind::Table(t) if t.fields.len() == 3));
    assert!(merged.comments.is_empty());
}

#[test]
fn a_conflicting_merge_fails_and_records_it_as_a_comment_on_the_element() {
    let (outcome, merged) = merge("conflict", "base", "renamed_ours", "renamed_theirs");
    let failure = outcome.err().expect("conflict");
    assert_eq!(
        (failure.code, failure.code.exit_code()),
        (ErrorCode::Conflict, 1)
    );
    assert_eq!(merged.models[0].diagram.elements[0].text, "Learner");
    let [comment] = merged.comments.as_slice() else {
        panic!("one comment, got {:?}", merged.comments);
    };
    assert_eq!(comment.element, Some(ElementId(1)));
    assert!(comment.text.contains("\"Pupil\""), "{}", comment.text);
}

#[test]
fn an_empty_base_merges_two_files_that_were_added() {
    let folder = folder("added");
    let empty = folder.join("base").to_string_lossy().into_owned();
    std::fs::write(&empty, "").expect("write");
    let out = folder.join("out.cardinal").to_string_lossy().into_owned();
    let same = fixture("base");
    let outcome = merge_driver(&empty, &same, &same, Some(&out), false);
    let merged = read_project(&out, false).expect("reads");
    std::fs::remove_dir_all(&folder).ok();
    assert!(outcome.is_ok());
    assert_eq!(merged, read_project(&same, false).expect("reads"));
}

fn text_of(old: &str, new: &str, format: DiffFormat) -> String {
    diff(&fixture(old), &fixture(new), format, None, None, false)
        .expect("diffs")
        .text
}

#[test]
fn the_text_diff_lists_elements_and_fields() {
    cardinal_i18n::set_language("en");
    let text = text_of("base", "new", DiffFormat::Text);
    for line in [
        "~ diagram m1 \"School\"",
        "  - table \"Course\" (#2)",
        "  + table \"Teacher\" (#3)",
        "  ~ table \"Student\" (#1): content",
        "      + field email",
        "      - field phone",
        "      ~ field id",
    ] {
        assert!(text.lines().any(|found| found == line), "{line}\n{text}");
    }
    assert_eq!(text_of("base", "base", DiffFormat::Text), "no differences");
}

#[test]
fn the_json_diff_names_each_change() {
    let value: Value =
        serde_json::from_str(&text_of("base", "new", DiffFormat::Json)).expect("json");
    let elements = &value["models"][0]["elements"];
    assert_eq!(elements[0]["change"], "removed");
    assert_eq!(elements[1]["fields"]["added"], json!(["email"]));
    assert_eq!(elements[2]["change"], "added");
}

#[test]
fn the_picture_marks_added_removed_and_changed_elements() {
    let svg = text_of("base", "new", DiffFormat::Svg);
    for class in ["added", "removed", "changed"] {
        assert!(svg.contains(&format!("class=\"{class}\"")), "{class}");
    }
    assert!(svg.ends_with("</svg>"));
    assert!(svg.contains("Course"), "the removed table is still drawn");
}

#[test]
fn the_summary_is_stable_and_shows_fields() {
    let first = textconv(&fixture("base"), false).expect("summary").text;
    assert_eq!(
        first,
        textconv(&fixture("base"), false).expect("summary").text
    );
    assert!(first.contains("model m1 \"School\" (logical)"), "{first}");
    assert!(
        first.contains("  #1 table \"Student\" at 40,40 size 160x80"),
        "{first}"
    );
    assert!(first.contains("    field phone text"), "{first}");
}

#[test]
fn setup_adds_the_attributes_once_and_configures_the_repository() {
    let folder = folder("setup");
    git(&folder, &["init", "-q"], false).expect("init");
    std::fs::write(folder.join(".gitattributes"), "*.png binary").expect("write");
    configure(&folder, false).expect("configures");
    let path = configure(&folder, false).expect("configures again");
    let attributes = std::fs::read_to_string(path).expect("read");
    let driver = git(&folder, &["config", "merge.cardinal.driver"], false).expect("config");
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(attributes, format!("*.png binary\n{ATTRIBUTES_LINE}\n"));
    assert_eq!(driver, "cardinal merge-driver %O %A %B");
}

#[test]
fn setup_without_write_only_prints() {
    let output = git_setup(false, false).expect("prints");
    assert!(output.text.contains(ATTRIBUTES_LINE));
    assert!(output
        .text
        .contains("git config diff.cardinal.textconv \"cardinal diff --textconv\""));
}
