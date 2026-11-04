//! Collision-free name generation shared by the editor and the converter.

/// `base` if `taken` rejects it, else the first of `base{sep}2`, `base{sep}3`, ... that `taken` rejects.
///
/// `taken` decides what a collision is, so callers choose case sensitivity and scope.
pub(crate) fn unique_suffixed(base: &str, sep: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}{sep}{n}"))
        .find(|candidate| !taken(candidate))
        .expect("an unbounded range always yields a free name")
}
