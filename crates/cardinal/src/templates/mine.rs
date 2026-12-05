use cardinal_core::Diagram;
use serde::{Deserialize, Serialize};

/// Name of the templates file inside the workspace folder, and the store key of the web build.
const KEY: &str = cardinal_core::space::TEMPLATES_FILE;

/// A diagram the user saved to start new ones from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mine {
    pub name: String,
    pub diagram: Diagram,
}

/// The saved templates, oldest first; empty when none were saved or the file cannot be read.
pub fn load(dir: Option<&std::path::Path>) -> Vec<Mine> {
    crate::store::read_json(dir, KEY)
}

/// Replaces the saved templates with `all`.
///
/// # Errors
///
/// Returns the serialization or file error, when the templates cannot be written.
pub fn save(dir: Option<&std::path::Path>, all: &[Mine]) -> anyhow::Result<()> {
    crate::store::write_in(dir, KEY, &serde_json::to_string(all)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_survives_the_round_trip_through_text() {
        let mine = Mine {
            name: "x".into(),
            diagram: crate::templates::Template::ALL[0].build(),
        };
        let text = serde_json::to_string(std::slice::from_ref(&mine)).unwrap();
        let back: Vec<Mine> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, vec![mine]);
    }
}
