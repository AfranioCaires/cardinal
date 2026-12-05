use cardinal_core::Diagram;
use serde::{Deserialize, Serialize};

/// Store key of the user's templates, shared by every window.
const KEY: &str = "templates.json";

/// A diagram the user saved to start new ones from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mine {
    pub name: String,
    pub diagram: Diagram,
}

/// The saved templates, oldest first; empty when none were saved or the file cannot be read.
pub fn load() -> Vec<Mine> {
    crate::store::read_json(KEY)
}

/// Replaces the saved templates with `all`.
///
/// # Errors
///
/// Returns the serialization error, when the templates cannot be written as JSON.
pub fn save(all: &[Mine]) -> serde_json::Result<()> {
    crate::store::write(KEY, &serde_json::to_string(all)?);
    Ok(())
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
