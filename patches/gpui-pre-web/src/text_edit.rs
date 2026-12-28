//! What an IME did to the hidden input, told from its text before and after.

use std::ops::Range;

/// An edit relative to the selection there was before it, in UTF-16 units.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TextEdit {
    pub removed_before: usize,
    pub removed_after: usize,
    /// What replaces the selection and the removed units around it.
    pub inserted: String,
}

/// Tells the edit that turned `old_text` into `new_text`.
///
/// A prefix/suffix diff is ambiguous when the inserted text shares
/// characters with what follows it (inserting "pactor " before "pact" also
/// reads as inserting "or pact" four units later). The edit's true position
/// is not ambiguous: the browser leaves the caret at the end of an IME edit,
/// so the suffix is anchored as "everything after the post-edit caret", and
/// the prefix is capped to fit. Greedy matching is only a fallback for edits
/// where the anchored suffix doesn't verify.
///
/// Neither side reaches into the old selection: the whole of it is replaced,
/// so characters the new text shares with it (typing "Sales of May" over a
/// selected "Sales 2026") belong to `inserted`.
pub(crate) fn text_edit(
    old_text: &str,
    new_text: &str,
    old_selection: Range<usize>,
    post_edit_caret: Option<usize>,
) -> TextEdit {
    let old_units: Vec<u16> = old_text.encode_utf16().collect();
    let new_units: Vec<u16> = new_text.encode_utf16().collect();
    let selection_start = old_selection.start.min(old_units.len());
    let selection_end = old_selection.end.clamp(selection_start, old_units.len());

    let suffix_length = post_edit_caret
        .map(|caret| new_units.len().saturating_sub(caret))
        .filter(|&suffix_length| {
            suffix_length <= old_units.len()
                && old_units[old_units.len() - suffix_length..]
                    == new_units[new_units.len() - suffix_length..]
        })
        .unwrap_or_else(|| {
            old_units
                .iter()
                .rev()
                .zip(new_units.iter().rev())
                .take_while(|(old_unit, new_unit)| old_unit == new_unit)
                .count()
        })
        .min(old_units.len() - selection_end);
    let prefix_length = old_units
        .iter()
        .zip(&new_units)
        .take_while(|(old_unit, new_unit)| old_unit == new_unit)
        .count()
        .min(selection_start)
        .min(new_units.len() - suffix_length);

    TextEdit {
        removed_before: selection_start - prefix_length,
        removed_after: old_units.len() - suffix_length - selection_end,
        inserted: String::from_utf16_lossy(
            &new_units[prefix_length..new_units.len() - suffix_length],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(removed_before: usize, removed_after: usize, inserted: &str) -> TextEdit {
        TextEdit {
            removed_before,
            removed_after,
            inserted: inserted.into(),
        }
    }

    #[test]
    fn text_typed_over_a_selection_keeps_what_it_shares_with_it() {
        assert_eq!(
            text_edit("Sales 2026", "Sales of May", 0..10, Some(12)),
            edit(0, 0, "Sales of May")
        );
        assert_eq!(text_edit("Sales", "S", 0..5, Some(1)), edit(0, 0, "S"));
        assert_eq!(
            text_edit("one two six", "one too six", 4..7, Some(7)),
            edit(0, 0, "too")
        );
        // Without a caret to go by, the end is not taken as kept either.
        assert_eq!(text_edit("abba", "a", 0..4, None), edit(0, 0, "a"));
    }

    #[test]
    fn edits_at_a_caret_stay_minimal() {
        assert_eq!(text_edit("pact", "pactor pact", 0..0, Some(7)), edit(0, 0, "pactor "));
        assert_eq!(text_edit("word", "wor", 4..4, Some(3)), edit(1, 0, ""));
        assert_eq!(text_edit("teh cat", "the cat", 3..3, Some(3)), edit(2, 0, "he"));
        assert_eq!(text_edit("abcd", "abd", 2..2, Some(2)), edit(0, 1, ""));
    }

    #[test]
    fn an_edit_away_from_the_caret_puts_back_what_is_between() {
        assert_eq!(text_edit("teh cat", "the cat", 7..7, Some(3)), edit(6, 0, "he cat"));
        assert_eq!(text_edit("a cat", "a cats", 1..1, Some(6)), edit(0, 4, " cats"));
    }
}
