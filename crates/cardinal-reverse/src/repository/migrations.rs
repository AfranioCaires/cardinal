//! SQL migration folders, replayed in order into one schema.

use cardinal_i18n::tr;

use super::SourceFile;
use crate::ddl::read_script;
use crate::schema::Schema;
use crate::sniff_dialect;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u128),
    Text(String),
}

/// `text` split into runs of digits and of other characters, so `2` sorts before `10`.
fn natural(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (run, tail) = rest.split_at(end);
        parts.push(match run.parse() {
            Ok(number) => Part::Number(number),
            Err(_) => Part::Text(run.to_ascii_lowercase()),
        });
        rest = tail;
    }
    parts
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The version of a Flyway file such as `V1_2__name.sql` (`prefix` `V`) or its undo (`U`).
fn flyway_version(name: &str, prefix: char) -> Option<Vec<u128>> {
    let (version, _) = name.strip_prefix(prefix)?.split_once("__")?;
    version
        .split(['.', '_'])
        .map(|part| part.parse().ok())
        .collect()
}

pub(super) fn is_flyway(name: &str) -> bool {
    flyway_version(name, 'V').is_some()
}

/// Scripts that revert a migration instead of applying it.
fn is_undo(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "down.sql"
        || [".down.sql", "_down.sql", ".rollback.sql", "_rollback.sql"]
            .iter()
            .any(|end| name.ends_with(end))
        || flyway_version(&name, 'u').is_some()
}

/// Versioned files first by version, then the rest by path, then Flyway's repeatable `R__` ones.
fn order(path: &str) -> (u8, Vec<u128>, Vec<Part>) {
    let name = file_name(path);
    match flyway_version(name, 'V') {
        Some(version) => (0, version, natural(path)),
        None => (
            if name.starts_with("R__") { 2 } else { 1 },
            Vec::new(),
            natural(path),
        ),
    }
}

/// `text` with the sections goose, dbmate and sql-migrate mark as "down" blanked, keeping line numbers.
fn up_only(text: &str) -> String {
    let mut down = false;
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let marker = line
            .trim()
            .strip_prefix("--")
            .map(|rest| rest.trim().to_ascii_lowercase());
        if let Some(marker) = marker {
            if ["+goose down", "migrate:down", "+migrate down"]
                .iter()
                .any(|m| marker.starts_with(m))
            {
                down = true;
            } else if ["+goose up", "migrate:up", "+migrate up"]
                .iter()
                .any(|m| marker.starts_with(m))
            {
                down = false;
            }
        }
        if !down {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

pub(super) fn replay(files: &[SourceFile], warnings: &mut Vec<String>) -> Schema {
    let mut files: Vec<&SourceFile> = files
        .iter()
        .filter(|file| !is_undo(file_name(&file.path)))
        .collect();
    files.sort_by_cached_key(|file| order(&file.path));
    // Array types would pass for SQL Server's bracketed names.
    let all: String = files
        .iter()
        .map(|file| file.text.replace("[]", ""))
        .collect::<Vec<_>>()
        .join("\n");
    let dialect = sniff_dialect(&all);
    let mut schema = Schema {
        name: tr!("reverse.imported_model").into(),
        tables: Vec::new(),
    };
    for file in files {
        let mut found = Vec::new();
        read_script(&mut schema, &up_only(&file.text), dialect, &mut found);
        warnings.extend(
            found
                .into_iter()
                .map(|warning| format!("{}: {warning}", file.path)),
        );
    }
    schema
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_sort_as_numbers() {
        let mut paths = vec![
            "m/R__views.sql",
            "m/V10__c.sql",
            "m/V1_1__b.sql",
            "m/V1__a.sql",
        ];
        paths.sort_by_cached_key(|path| order(path));
        assert_eq!(
            paths,
            [
                "m/V1__a.sql",
                "m/V1_1__b.sql",
                "m/V10__c.sql",
                "m/R__views.sql"
            ]
        );
        assert!(natural("m/2_b.sql") < natural("m/10_a.sql"));
    }

    #[test]
    fn down_sections_and_files_are_left_out() {
        assert!(is_undo("000001_init.down.sql"));
        assert!(is_undo("U1__init.sql"));
        assert!(!is_undo("users.sql"));
        let text = "-- +goose Up\nA;\n-- +goose Down\nB;\n";
        assert_eq!(up_only(text), "-- +goose Up\nA;\n\n\n");
    }
}
