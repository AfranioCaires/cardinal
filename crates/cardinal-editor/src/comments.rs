//! Review comments: threads pinned to a model, one of its elements or a spot, kept in the project.

use cardinal_core::codec::civil_from_days;
use cardinal_core::paper::BlockId;
use cardinal_core::project::Comment;
use cardinal_core::ElementId;
use cardinal_i18n::tr;

use crate::doc::Document;

/// Formats Unix seconds as `YYYY-MM-DDTHH:MM:SSZ`, valid for every date from 1970 on.
pub fn rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The Unix seconds of an RFC 3339 timestamp as [`rfc3339`] writes it.
pub fn parse_secs(text: &str) -> Option<u64> {
    let num = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    // Howard Hinnant, days_from_civil: https://howardhinnant.github.io/date_algorithms.html#days_from_civil
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// How long ago `created` was at Unix second `now`, as a comment shows it.
pub fn when(created: &str, now: u64) -> String {
    let Some(secs) = parse_secs(created) else {
        return created.to_string();
    };
    let ago = now.saturating_sub(secs);
    match ago {
        0..60 => tr!("comments.now").into(),
        60..3600 => tr!("comments.min_ago", n = ago / 60),
        3600..86_400 => tr!("comments.hours_ago", n = ago / 3600),
        86_400..172_800 => tr!("comments.yesterday").into(),
        172_800..604_800 => tr!("comments.days_ago", n = ago / 86_400),
        _ => match (created.get(8..10), created.get(5..7), created.get(0..4)) {
            (Some(day), Some(month), Some(year)) => format!("{day}/{month}/{year}"),
            _ => created.to_string(),
        },
    }
}

/// The threads the comments list shows for what is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Threads {
    /// The one selected element the list is narrowed to.
    pub focus: Option<ElementId>,
    /// The ids of the threads shown, oldest first.
    pub shown: Vec<u32>,
    /// How many of the threads are resolved.
    pub resolved: usize,
}

/// The threads of the open item, narrowed to the one selected element of a diagram, with the resolved ones only when
/// `show_resolved`.
pub fn threads(doc: &Document, show_resolved: bool) -> Threads {
    let focus = match doc.selection.as_slice() {
        [one] if doc.active_paper.is_none() => Some(*one),
        _ => None,
    };
    let all: Vec<&Comment> = doc
        .project_ref()
        .comments
        .iter()
        .filter(|c| &c.model == doc.open_item() && c.reply_to.is_none())
        .filter(|c| focus.is_none() || c.element == focus)
        .collect();
    Threads {
        focus,
        shown: all
            .iter()
            .filter(|c| show_resolved || !c.resolved)
            .map(|c| c.id)
            .collect(),
        resolved: all.iter().filter(|c| c.resolved).count(),
    }
}

/// The threads of the open paper in the order of the blocks they are pinned to, the resolved ones only when
/// `show_resolved`.
pub fn paper_threads(doc: &Document, show_resolved: bool) -> Threads {
    let paper = doc.paper();
    let mut all: Vec<&Comment> = doc
        .project_ref()
        .comments
        .iter()
        .filter(|c| &c.model == doc.open_item() && c.reply_to.is_none())
        .collect();
    all.sort_by_key(|c| c.block.and_then(|b| paper.and_then(|p| p.index_of(b))));
    Threads {
        focus: None,
        shown: all
            .iter()
            .filter(|c| show_resolved || !c.resolved)
            .map(|c| c.id)
            .collect(),
        resolved: all.iter().filter(|c| c.resolved).count(),
    }
}

/// The replies to thread `id` in the open item.
pub fn replies(doc: &Document, id: u32) -> Vec<&Comment> {
    doc.project_ref()
        .comments
        .iter()
        .filter(|r| r.reply_to == Some(id) && &r.model == doc.open_item())
        .collect()
}

/// Posts `text` by `author` at `created` on the open item: as a reply to `reply_to`, else pinned to `element`.
pub fn post(
    doc: &mut Document,
    text: &str,
    author: &str,
    reply_to: Option<u32>,
    element: Option<ElementId>,
    created: String,
) {
    post_on(doc, text, author, reply_to, (element, None), created);
}

/// Posts `text` by `author` at `created` on the open paper: as a reply to `reply_to`, else pinned to `block`.
pub fn post_on_block(
    doc: &mut Document,
    text: &str,
    author: &str,
    reply_to: Option<u32>,
    block: Option<BlockId>,
    created: String,
) {
    post_on(doc, text, author, reply_to, (None, block), created);
}

fn post_on(
    doc: &mut Document,
    text: &str,
    author: &str,
    reply_to: Option<u32>,
    (element, block): (Option<ElementId>, Option<BlockId>),
    created: String,
) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let model = doc.open_item().clone();
    let (element, block) = reply_to.map_or((element, block), |_| (None, None));
    doc.edit_project(|project| {
        let id = project.next_comment_id();
        project.comments.push(Comment {
            id,
            model,
            element,
            block,
            author: author.trim().to_string(),
            text: text.to_string(),
            created,
            resolved: false,
            reply_to,
            at: None,
        });
    });
}

/// Applies `change` to comment `id` as one project edit; does nothing when it no longer exists.
pub fn edit(doc: &mut Document, id: u32, change: impl FnOnce(&mut Comment)) {
    doc.edit_project(|project| {
        if let Some(comment) = project.comments.iter_mut().find(|c| c.id == id) {
            change(comment);
        }
    });
}

/// Deletes comment `id` with its replies.
pub fn delete(doc: &mut Document, id: u32) {
    doc.edit_project(|project| {
        project
            .comments
            .retain(|c| c.id != id && c.reply_to != Some(id))
    });
}

#[cfg(test)]
mod tests {
    use cardinal_core::project::Project;
    use cardinal_core::{edit as create, Diagram, DiagramKind, ElementKind, Point};

    use super::*;

    #[test]
    fn timestamps_round_trip() {
        for secs in [0, 951_782_400, 1_794_168_180, 4_102_444_799] {
            assert_eq!(parse_secs(&rfc3339(secs)), Some(secs));
        }
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(when("2000-02-29T00:00:00Z", 951_782_400 + 90), "1 min ago");
    }

    #[test]
    fn a_thread_narrows_to_its_element_and_goes_with_its_replies() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "c");
        let entity = create::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
        let mut doc = Document::from_project(1, Project::single(diagram));
        post(&mut doc, "  ", "Ana", None, None, String::new());
        assert!(doc.project_ref().comments.is_empty());
        post(&mut doc, "On the model", "Ana", None, None, String::new());
        post(&mut doc, "On it", "Ana", None, Some(entity), String::new());
        doc.select(vec![entity]);
        let narrowed = threads(&doc, false);
        assert_eq!(narrowed.focus, Some(entity));
        assert_eq!(narrowed.shown.len(), 1);
        let thread = narrowed.shown[0];
        post(
            &mut doc,
            "Reply",
            "Bia",
            Some(thread),
            Some(entity),
            String::new(),
        );
        assert_eq!(replies(&doc, thread).len(), 1);
        edit(&mut doc, thread, |c| c.resolved = true);
        let after = threads(&doc, false);
        assert_eq!((after.shown.len(), after.resolved), (0, 1));
        delete(&mut doc, thread);
        assert_eq!(doc.project_ref().comments.len(), 1);
    }
}
