/// Name of the library file inside the workspace folder, and the store key of the web build.
const KEY: &str = cardinal_core::space::LIBRARY_FILE;

pub use cardinal_editor::library::{suggest_name, Item};

/// The saved items, oldest first; empty when none were saved or the file cannot be read.
pub fn load(dir: Option<&std::path::Path>) -> Vec<Item> {
    crate::store::read_json(dir, KEY)
}

/// Replaces the saved items with `items`.
///
/// # Errors
///
/// Returns the serialization or file error, when the items cannot be written.
pub fn save(dir: Option<&std::path::Path>, items: &[Item]) -> anyhow::Result<()> {
    crate::store::write_in(dir, KEY, &serde_json::to_string(items)?)
}
