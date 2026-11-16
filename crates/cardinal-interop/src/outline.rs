use cardinal_core::edit::create_shape;
use cardinal_core::mind;
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, Point};

use crate::util::one_line;

/// One topic of an outline: how deep it sits (zero for the top) and its text.
pub type Topic = (usize, String);

/// Reads a Markdown outline: headings (`#` is the top level, `##` the next and so on), list items (`-`, `*`, `+`
/// or `1.`) nested by indent below the last heading, and plain indented lines. Levels that skip a step are pulled
/// up so every topic sits right under one above it. Returns `None` unless there are at least two topics.
pub fn topics_from_markdown(text: &str) -> Option<Vec<Topic>> {
    let mut out: Vec<Topic> = Vec::new();
    let mut base = 0;
    for line in text.lines() {
        let body = line.trim_start();
        if body.is_empty() {
            continue;
        }
        let indent: usize = line[..line.len() - body.len()]
            .chars()
            .map(|c| [1, 2][(c == '\t') as usize])
            .sum::<usize>()
            / 2;
        let hashes = body.chars().take_while(|c| *c == '#').count();
        let heading = body[hashes..].strip_prefix(' ').filter(|_| hashes > 0);
        if let Some(text) = heading {
            out.push((hashes - 1, text.trim().to_string()));
            base = hashes;
            continue;
        }
        let item = list_item(body).unwrap_or(body).trim();
        if !item.is_empty() {
            out.push((base + indent, item.to_string()));
        }
    }
    let mut prev: Option<usize> = None;
    for topic in out.iter_mut() {
        topic.0 = topic.0.min(prev.map_or(0, |p| p + 1));
        prev = Some(topic.0);
    }
    (out.len() >= 2).then_some(out)
}

/// The text of list item `body` after its bullet or number, or `None` when it is not a list item.
fn list_item(body: &str) -> Option<&str> {
    let bullet = ["- ", "* ", "+ "].iter().find_map(|b| body.strip_prefix(b));
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    let numbered = body[digits..].strip_prefix(". ").filter(|_| digits > 0);
    bullet.or(numbered)
}

/// Adds `topics` to mind map `diagram` and returns the new topics in outline order. Under `parent` they become its
/// branch; without one the first top topic becomes a central topic and later top topics hang from it. Each topic
/// goes where [`mind::add_topic`] puts it; laying the map out is left to the caller.
pub fn add_topics(
    diagram: &mut Diagram,
    parent: Option<ElementId>,
    topics: &[Topic],
) -> Vec<ElementId> {
    let mut out = Vec::new();
    // chain[k] is the latest topic on level k, the parent (if any) being level 0.
    let mut chain: Vec<ElementId> = parent.into_iter().collect();
    let shift = parent.is_some() as usize;
    for (i, (depth, text)) in topics.iter().enumerate() {
        let level = [depth + shift, (*depth).max(1)][(parent.is_none() && i > 0) as usize];
        chain.truncate(level);
        let id = match chain.last().copied() {
            Some(up) => match mind::add_topic(diagram, up) {
                Ok(id) => id,
                Err(_) => continue,
            },
            None => {
                let Some(def) = shapes::def("mind_root") else {
                    continue;
                };
                create_shape(diagram, def, Point::new(0.0, 0.0))
            }
        };
        if let Some(element) = diagram.get_mut(id) {
            element.set_text(text.clone());
        }
        chain.push(id);
        out.push(id);
    }
    out
}

/// A new mind map named `name` from Markdown outline `text`, laid out; `None` when the text holds fewer than two
/// topics.
pub fn mind_map_from_markdown(text: &str, name: &str) -> Option<Diagram> {
    let topics = topics_from_markdown(text)?;
    let mut diagram = Diagram::new(DiagramKind::MindMap, name);
    add_topics(&mut diagram, None, &topics);
    Some(diagram)
}

/// The mind maps of `diagram` as Markdown: each central topic a `#` heading and its branches a nested list.
pub fn markdown_from_mind(diagram: &Diagram) -> String {
    let links = mind::parents(diagram);
    let mut out = String::new();
    let roots = diagram
        .elements
        .iter()
        .filter(|e| mind::is_topic(e) && !links.contains_key(&e.id));
    for root in roots {
        out.push_str(&format!("# {}\n\n", one_line(&root.text)));
        let mut stack: Vec<(ElementId, usize)> = mind::children(diagram, &links, root.id)
            .into_iter()
            .rev()
            .map(|c| (c, 0))
            .collect();
        while let Some((id, depth)) = stack.pop() {
            let text = diagram.get(id).map_or("", |e| e.text.as_str());
            out.push_str(&format!("{}- {}\n", "  ".repeat(depth), one_line(text)));
            stack.extend(
                mind::children(diagram, &links, id)
                    .into_iter()
                    .rev()
                    .map(|c| (c, depth + 1)),
            );
        }
        out.push('\n');
    }
    out.trim_end().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_lists_and_indents_make_one_outline() {
        let md = "# Launch\n\n## Marketing\n- Social\n  - Video\n* Press\n## Product\n1. Beta\n";
        let topics = topics_from_markdown(md).unwrap();
        let depths: Vec<usize> = topics.iter().map(|t| t.0).collect();
        assert_eq!(depths, [0, 1, 2, 3, 2, 1, 2]);
        assert_eq!(topics[3].1, "Video");
        assert_eq!(topics[6].1, "Beta");
        assert!(topics_from_markdown("just one line").is_none());
        let jumpy = topics_from_markdown("Root\n      Deep").unwrap();
        assert_eq!(jumpy[1].0, 1, "a skipped level is pulled up");
    }

    #[test]
    fn a_mind_map_round_trips_through_markdown() {
        let md = "# Launch\n\n- Marketing\n  - Social\n  - Press\n- Product\n  - Beta\n";
        let diagram = mind_map_from_markdown(md, "t").unwrap();
        let links = mind::parents(&diagram);
        assert_eq!(links.len(), 5);
        assert_eq!(markdown_from_mind(&diagram), md);
    }
}
