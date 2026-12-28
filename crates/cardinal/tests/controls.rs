//! Fails when a control is built outside the helpers of `ui.rs`, or when a call site gives a control a size of its own.
//!
//! Buttons come from `ui::control` (a closed set of `ButtonVariant` and `ButtonSize`) or the helpers built on it, text
//! fields from `ui::input`, `ui::textarea`, `ui::inline_textarea` and `ui::number_input`, closed lists from
//! `ui::select`. A call site adds content, color and layout; it never adds a pixel height, text size or corner radius
//! of its own: those come from `ui::height`, `ui::text_size` and `ui::radius`.

use std::fs;
use std::path::{Path, PathBuf};

/// Constructors that only `ui.rs` may call.
const CONSTRUCTORS: [&str; 4] = [
    "Button::new(",
    "Input::new(",
    "Textarea::new(",
    "NumberInput::new(",
];

/// Constructors kept outside `ui.rs`, each with the line that makes it and why the helpers cannot express it.
const ALLOWED_CONSTRUCTORS: [(&str, &str, &str); 2] = [
    (
        "canvas/pins/view.rs",
        "Button::new(SharedString::from(format!(\"pin-{id}\")))",
        "a comment pin is a round marker as big as the pin drawn on the canvas, not a toolbar control",
    ),
    (
        "slides/stage.rs",
        "Input::new(&self.slides.title_input)",
        "the title typed in place on a slide is as tall as the slide's own text, which scales with the zoom",
    ),
];

/// Constructors of controls whose builder chain is checked for sizes of their own.
const CHAIN_ROOTS: [&str; 19] = [
    "ui::control(",
    "ui::button(",
    "ui::button_if(",
    "ui::button_with(",
    "ui::dialog_button(",
    "ui::icon_button(",
    "ui::icon_button_if(",
    "ui::bar_icon_button(",
    "ui::small_icon_button(",
    "ui::face_button(",
    "ui::plain_button(",
    "ui::input(",
    "ui::textarea(",
    "ui::inline_textarea(",
    "ui::number_input(",
    "ui::select(",
    "ui::segmented(",
    "ui::toggle(",
    "ui::field_toggle(",
];

const SIZE_METHODS: [&str; 6] = [
    ".h(",
    ".min_h(",
    ".max_h(",
    ".size(",
    ".text_size(",
    ".line_height(",
];

/// Chain lines that keep a pixel size, with why a design-system token cannot give it.
const ALLOWED_SIZES: [(&str, &str, &str); 12] = [
    (
        "inspector/colors.rs",
        ".rounded(px(radius + optical::RING_GAP))",
        "a color swatch rounds its frame to follow the corner of the swatch inside it",
    ),
    (
        "panels/icons.rs",
        ".size(px(CELL))",
        "a cell of the icon grid, which the grid's column count derives from",
    ),
    (
        "panels/settings/language.rs",
        ".h(px(44.0))",
        "a language row is two lines high, even when its name and its native name are the same, so rows line up",
    ),
    (
        "paper/props.rs",
        ".h(px(158.0))",
        "the preview of the paper's logo, which is a picture and not a control",
    ),
    (
        "shell/onboarding/screens.rs",
        ".h(px(44.0))",
        "an onboarding choice is a card of two lines, larger than a button",
    ),
    (
        "shell/start/cards.rs",
        ".h(px(42.0))",
        "a row of the start screen's list holds a thumbnail and two lines",
    ),
    (
        "phone/home.rs",
        ".h(px(look::FILE_ROW))",
        "a file row of the phone holds a thumbnail and two lines, as board 01 draws it",
    ),
    (
        "phone/look/canvas.rs",
        ".h(px(height))",
        "a row of a phone sheet takes the height its board gives that sheet",
    ),
    (
        "phone/manage.rs",
        ".h(px(look::ROW))",
        "a row of the phone file menu is as tall as board 01 draws it",
    ),
    (
        "phone/props.rs",
        ".h(px(GRIP))",
        "the strip a finger pulls the properties sheet by, not a button that shows",
    ),
    (
        "phone/toolbar.rs",
        ".rounded(px(look::canvas::TOOL_RADIUS))",
        "a tool of the phone canvas bar rounds to the corner of the floating bar around it",
    ),
    (
        "phone/writer.rs",
        ".min_h(px(TAIL))",
        "the empty page under the text, which a tap writes into",
    ),
];

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Every source file under `src` except `ui.rs`, as its path relative to `src` and its lines before the tests.
fn files() -> Vec<(String, Vec<String>)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut paths = Vec::new();
    sources(&src, &mut paths);
    paths
        .into_iter()
        .filter_map(|path| {
            let name = path
                .strip_prefix(&src)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if name == "ui.rs" {
                return None;
            }
            let text = fs::read_to_string(&path).ok()?;
            let lines = text
                .lines()
                .take_while(|line| !line.starts_with("#[cfg(test)]"))
                .map(str::to_string)
                .collect();
            Some((name, lines))
        })
        .collect()
}

#[test]
fn controls_are_built_by_the_ui_helpers() {
    let mut offenders = Vec::new();
    for (name, lines) in files() {
        for (at, line) in lines.iter().enumerate() {
            let text = line.trim();
            if text.starts_with("//") || text.starts_with("use ") {
                continue;
            }
            let builds = CONSTRUCTORS.iter().any(|constructor| {
                line.match_indices(constructor).any(|(start, _)| {
                    !line[..start].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                })
            });
            let allowed = ALLOWED_CONSTRUCTORS
                .iter()
                .any(|(file, needle, _)| *file == name && line.contains(needle));
            if builds && !allowed {
                offenders.push(format!("{name}:{}", at + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "build the control with the `ui` helpers (ui::control, ui::input, ui::textarea, ui::select…): {offenders:?}"
    );
}

#[test]
fn no_control_has_a_size_of_its_own() {
    let mut offenders = Vec::new();
    for (name, lines) in files() {
        for (at, line) in lines.iter().enumerate() {
            if !CHAIN_ROOTS.iter().any(|root| line.contains(root)) {
                continue;
            }
            let base = indent(line);
            let chain: Vec<usize> = (at + 1..lines.len())
                .take_while(|&i| lines[i].trim().is_empty() || indent(&lines[i]) > base)
                .filter(|&i| lines[i].trim_start().starts_with('.'))
                .collect();
            let Some(&first) = chain.first() else {
                continue;
            };
            let level = indent(&lines[first]);
            for i in chain.into_iter().filter(|&i| indent(&lines[i]) == level) {
                let text = lines[i].trim();
                let sized = SIZE_METHODS.iter().any(|method| {
                    text.starts_with(method) && text[method.len()..].starts_with("px(")
                }) || (text.starts_with(".rounded") && text.contains("(px("));
                let allowed = ALLOWED_SIZES
                    .iter()
                    .any(|(file, needle, _)| *file == name && text.contains(needle));
                if sized && !allowed {
                    offenders.push(format!("{name}:{}", i + 1));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a control takes its height, text size and radius from ui::height, ui::text_size and ui::radius: {offenders:?}"
    );
}
