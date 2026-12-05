//! Searching the elements of every project in a workspace.
use std::path::{Path, PathBuf};

use crate::project::ModelId;
use crate::text::fold;
use crate::{format, ElementId};

use super::SpaceFiles;

/// Deepest folder level below the workspace root that is searched.
const MAX_DEPTH: usize = 4;

/// Most project files read for one index, so a folder full of unrelated files cannot stall the search.
const MAX_FILES: usize = 500;

/// One element with text, in one model of one project file.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub project: String,
    pub model: ModelId,
    pub model_name: String,
    pub element: ElementId,
    /// The element's text, with its lines joined by spaces.
    pub text: String,
    /// The element kind's label, such as `Entity` or `Table`.
    pub kind: String,
}

fn project_files(files: &dyn SpaceFiles, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(mut entries) = files.entries(dir) else {
        return;
    };
    entries.sort();
    for (path, folder) in entries {
        if out.len() >= MAX_FILES {
            return;
        }
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if !folder {
            if path.extension().is_some_and(|extension| extension == format::EXTENSION) {
                out.push(path);
            }
        } else if depth < MAX_DEPTH {
            project_files(files, &path, depth + 1, out);
        }
    }
}

/// Reads every `.cardinal` file under `root`, plus the files in `extra` (such as the recent files kept elsewhere),
/// and lists their elements that have text. Files that cannot be read as projects are skipped.
pub fn index(files: &dyn SpaceFiles, root: &Path, extra: &[PathBuf]) -> Vec<Entry> {
    let mut paths = Vec::new();
    project_files(files, root, 0, &mut paths);
    for path in extra {
        if !paths.contains(path) {
            paths.push(path.clone());
        }
    }
    let mut found = Vec::new();
    for path in paths {
        let Some(project) = files
            .read(&path)
            .ok()
            .and_then(|text| format::read(&text).ok())
        else {
            continue;
        };
        for model in &project.models {
            for element in model
                .diagram
                .elements
                .iter()
                .filter(|element| !element.kind.is_line() && !element.text.trim().is_empty())
            {
                found.push(Entry {
                    path: path.clone(),
                    project: project.name.clone(),
                    model: model.id.clone(),
                    model_name: model.diagram.name.clone(),
                    element: element.id,
                    text: element.text.split_whitespace().collect::<Vec<_>>().join(" "),
                    kind: element.kind.label().to_string(),
                });
            }
        }
    }
    found
}

/// The entries whose text, project or model name contains every word of `query`, ignoring case and accents, with the
/// ones whose own text matches first. At most `limit` are returned; an empty query matches nothing.
pub fn find<'a>(entries: &'a [Entry], query: &str, limit: usize) -> Vec<&'a Entry> {
    let folded = fold(query);
    let words: Vec<&str> = folded.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut matched: Vec<(bool, &Entry)> = entries
        .iter()
        .filter_map(|entry| {
            let text = fold(&entry.text);
            let around = format!("{} {} {}", fold(&entry.project), fold(&entry.model_name), text);
            if !words.iter().all(|word| around.contains(word)) {
                return None;
            }
            Some((words.iter().all(|word| text.contains(word)), entry))
        })
        .collect();
    matched.sort_by_key(|(own, _)| !own);
    matched.into_iter().take(limit).map(|(_, entry)| entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;
    use crate::space::tests::Memory;
    use crate::{edit, shapes, Diagram, DiagramKind, Point};

    fn project_with(name: &str, texts: &[&str]) -> String {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "Main");
        let def = shapes::def("flow_process").unwrap();
        for (i, text) in texts.iter().enumerate() {
            let id = edit::create_shape(&mut diagram, def, Point::new(i as f32 * 200.0, 0.0));
            diagram.get_mut(id).unwrap().text = (*text).to_string();
        }
        let mut project = Project::single(diagram);
        project.name = name.to_string();
        format::write(&project).unwrap()
    }

    fn disk() -> Memory {
        let files = Memory::default();
        files
            .write(
                Path::new("w/projects/sales.cardinal"),
                &project_with("Sales", &["Pedido", "Cliente\nfinal"]),
            )
            .unwrap();
        files
            .write(
                Path::new("w/notes/hr.cardinal"),
                &project_with("HR", &["Funcionário"]),
            )
            .unwrap();
        files
            .write(Path::new("w/projects/other.txt"), "not a project")
            .unwrap();
        files
            .write(Path::new("w/.hidden/x.cardinal"), &project_with("X", &["Pedido"]))
            .unwrap();
        files
    }

    #[test]
    fn the_index_reads_every_project_below_the_root() {
        let found = index(&disk(), Path::new("w"), &[]);
        let texts: Vec<&str> = found.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["Funcionário", "Pedido", "Cliente final"]);
    }

    #[test]
    fn the_index_includes_the_extra_files_once() {
        let files = disk();
        files
            .write(Path::new("far/away.cardinal"), &project_with("Far", &["Longe"]))
            .unwrap();
        let extra = [
            PathBuf::from("far/away.cardinal"),
            PathBuf::from("w/projects/sales.cardinal"),
        ];
        let found = index(&files, Path::new("w"), &extra);
        assert_eq!(found.len(), 4);
        assert!(found.iter().any(|e| e.project == "Far"));
    }

    #[test]
    fn a_broken_project_does_not_stop_the_index() {
        let files = disk();
        files
            .write(Path::new("w/projects/bad.cardinal"), "{ nope")
            .unwrap();
        assert_eq!(index(&files, Path::new("w"), &[]).len(), 3);
    }

    #[test]
    fn find_ignores_case_and_accents_and_needs_every_word() {
        let found = index(&disk(), Path::new("w"), &[]);
        let hits = find(&found, "FUNCIONARIO", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].project, "HR");
        assert_eq!(find(&found, "cliente final", 10).len(), 1);
        assert!(find(&found, "cliente zzz", 10).is_empty());
        assert!(find(&found, "   ", 10).is_empty());
    }

    #[test]
    fn find_ranks_own_text_before_the_project_name_and_honors_the_limit() {
        let found = index(&disk(), Path::new("w"), &[]);
        let hits = find(&found, "sales", 10);
        assert_eq!(hits.len(), 2, "the project name matches its elements");
        let hits = find(&found, "pedido", 1);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "Pedido");
        let mixed = find(&found, "sales cliente", 10);
        assert_eq!(mixed.len(), 1);
    }

    #[test]
    fn a_hit_names_the_file_the_model_and_the_element_to_jump_to() {
        let found = index(&disk(), Path::new("w"), &[]);
        let hit = find(&found, "funcionario", 1)[0];
        assert_eq!(hit.path, Path::new("w/notes").join("hr.cardinal"));
        assert_eq!(hit.model, ModelId("m1".into()));
        assert_eq!(hit.model_name, "Main");
        assert_eq!(hit.kind, "Process");
    }
}
