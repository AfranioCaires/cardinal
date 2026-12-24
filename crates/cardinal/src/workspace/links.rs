use cardinal_core::extra::{page_link, PAGE_ID};
use cardinal_core::layout::drawn_bounds;
use cardinal_core::paper::{BlockId, BlockKind, Paper};
use cardinal_core::presentation::SlideId;
use cardinal_core::project::ModelId;
use cardinal_core::refs::{is_project_link, LinkTarget, Refs, Use};
use cardinal_core::{DiagramKind, Element, ElementId, ElementKind, Point, Rect};
use cardinal_i18n::tr;
use gpui::Context;

use super::{Tone, Workspace};
use crate::doc::Document;

/// The link badge of an element whose drawn box is `bounds`: a square of 14 pixels inside its bottom-right corner.
pub fn badge_rect(bounds: Rect, zoom: f32) -> Rect {
    let side = 14.0 / zoom;
    let margin = 3.0 / zoom;
    Rect::new(
        bounds.right() - side - margin,
        bounds.bottom() - side - margin,
        side,
        side,
    )
}

/// The page id of model `id`, given to it now if it has none, so links to it survive a draw.io round trip.
fn ensure_page(doc: &mut Document, id: &ModelId) -> String {
    let page = doc.refs().page_of(id);
    if *id == doc.active_model {
        doc.diagram
            .extra
            .entry(PAGE_ID.into())
            .or_insert(page.clone());
    } else if doc
        .model_diagram(id)
        .is_some_and(|d| !d.extra.contains_key(PAGE_ID))
    {
        let wanted = page.clone();
        doc.edit_project(|project| {
            if let Some(model) = project.model_mut(id) {
                model.diagram.extra.insert(PAGE_ID.into(), wanted);
            }
        });
    }
    page
}

impl Document {
    /// The project as its element links see it, with the diagram being edited.
    pub(crate) fn refs(&self) -> Refs<'_> {
        Refs {
            project: self.project_ref(),
            live: Some((&self.active_model, &self.diagram)),
        }
    }
}

/// The first line of the element's text, else the name of its kind.
pub(crate) fn element_name(element: &Element) -> String {
    let line = element.text.lines().next().unwrap_or_default().trim();
    if line.is_empty() {
        element.kind.label().to_string()
    } else {
        line.to_string()
    }
}

/// The documents and headings of the project an element can link to, in order, headings indented under their
/// document.
pub(crate) fn paper_targets(doc: &Document) -> Vec<(String, LinkTarget)> {
    let mut targets = Vec::new();
    for paper in &doc.project_ref().papers {
        targets.push((paper.name.clone(), LinkTarget::Paper(paper.id.clone())));
        for block in &paper.blocks {
            let BlockKind::Heading { level, text } = &block.kind else {
                continue;
            };
            let title = text.without_notes();
            if title.trim().is_empty() {
                continue;
            }
            let indent = "  ".repeat(usize::from((*level).clamp(1, 6)));
            targets.push((
                format!("{indent}{}", title.trim()),
                LinkTarget::Heading(paper.id.clone(), block.id),
            ));
        }
    }
    targets
}

/// The heading `block` falls under, else its position in the paper.
fn block_place(paper: &Paper, block: BlockId) -> String {
    let at = paper.blocks.iter().position(|b| b.id == block).unwrap_or(0);
    paper
        .blocks
        .iter()
        .take(at + 1)
        .rev()
        .find_map(|b| match &b.kind {
            BlockKind::Heading { text, .. } => Some(text.without_notes().trim().to_string()),
            _ => None,
        })
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| format!("#{}", at + 1))
}

/// What a place that uses something reads in a list: its path in the project, and the kind of its tab.
pub(crate) fn use_label(doc: &Document, place: &Use) -> Option<(String, &'static str)> {
    let project = doc.project_ref();
    Some(match place {
        Use::Element { model, element } => {
            let diagram = doc.model_diagram(model)?;
            (
                format!(
                    "{} › {}",
                    diagram.name,
                    element_name(diagram.get(*element)?)
                ),
                (crate::kinds::ui(diagram.kind).chip)(),
            )
        }
        Use::Block { paper, block } => {
            let paper = project.paper(paper)?;
            (
                format!("{} › {}", paper.name, block_place(paper, *block)),
                tr!("shell.chip.paper"),
            )
        }
        Use::Slide {
            presentation,
            slide,
        } => {
            let presentation = project.presentation(presentation)?;
            let at = presentation.index_of(*slide)?;
            let title = presentation.slide(*slide)?.title.without_notes();
            let title = match title.trim() {
                "" => tr!("slides.slide_n", n = at + 1),
                title => format!("{}. {title}", at + 1),
            };
            (
                format!("{} › {title}", presentation.name),
                tr!("shell.chip.presentation"),
            )
        }
    })
}

impl Workspace {
    /// The element whose link badge is under `point`.
    pub(crate) fn link_badge_at(&self, point: Point) -> Option<ElementId> {
        let doc = self.doc()?;
        let diagram = &doc.diagram;
        doc.hit_index()
            // The badge is 14 pixels plus a 3 pixel margin inside the corner, so on a small element it reaches past the left and top edges.
            .near(point, 20.0 / doc.zoom)
            .into_iter()
            .rev()
            .filter_map(|at| diagram.elements.get(at))
            .filter(|e| {
                !e.link.is_empty() && !matches!(e.kind, ElementKind::Line(_)) && diagram.shown(e)
            })
            .find(|e| {
                badge_rect(drawn_bounds(e), doc.zoom)
                    .inflate(2.0 / doc.zoom)
                    .contains(point)
            })
            .map(|e| e.id)
    }

    /// Follows the link of element `id`: switches to the linked diagram, or opens the address in the browser.
    pub fn open_link(&mut self, id: ElementId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(link) = doc.diagram.get(id).map(|e| e.link.trim().to_string()) else {
            return;
        };
        if link.is_empty() {
            return;
        }
        if is_project_link(&link) {
            match doc.refs().resolve(&link) {
                Some(target) => self.follow(target, cx),
                None => self.say(
                    crate::workspace::said!(tr!("canvas.link_missing_target")),
                    Tone::Error,
                ),
            }
            return;
        }
        let schemed = link.contains("://") || link.starts_with("mailto:");
        let url = if schemed {
            link
        } else {
            format!("https://{link}")
        };
        cx.open_url(&url);
    }

    /// Opens what a project link leads to.
    pub(crate) fn follow(&mut self, target: LinkTarget, cx: &mut Context<Self>) {
        match target {
            LinkTarget::Model(id) | LinkTarget::Paper(id) => self.switch_model(&id, cx),
            LinkTarget::Element(model, element) => self.show_element(&model, element, cx),
            LinkTarget::Heading(paper, block) => self.show_block(&paper, block, cx),
        }
    }

    /// Opens what a place of the where-used list names, and shows the place itself.
    pub(crate) fn show_use(&mut self, place: Use, cx: &mut Context<Self>) {
        match place {
            Use::Element { model, element } => self.show_element(&model, element, cx),
            Use::Block { paper, block } => self.show_block(&paper, block, cx),
            Use::Slide {
                presentation,
                slide,
            } => self.show_slide(&presentation, slide, cx),
        }
    }

    fn show_element(&mut self, model: &ModelId, element: ElementId, cx: &mut Context<Self>) {
        self.switch_model(model, cx);
        let found = self
            .doc()
            .is_some_and(|d| d.active_model == *model && d.diagram.get(element).is_some());
        if !found {
            self.say(
                crate::workspace::said!(tr!("canvas.link_missing_target")),
                Tone::Error,
            );
            return;
        }
        self.reveal(element, cx);
    }

    fn show_block(&mut self, paper: &ModelId, block: BlockId, cx: &mut Context<Self>) {
        self.switch_model(paper, cx);
        if self
            .doc()
            .and_then(|d| d.paper())
            .is_some_and(|p| p.id == *paper)
        {
            self.paper_mark_block(block, cx);
        }
    }

    fn show_slide(&mut self, presentation: &ModelId, slide: SlideId, cx: &mut Context<Self>) {
        self.switch_model(presentation, cx);
        if self.presentation().is_some_and(|p| p.id == *presentation) {
            self.select_slide(slide, cx);
        }
    }

    /// Links element `id` to `target`, or removes its link, as one undo step. A diagram without a page id gets its
    /// model id as one, so the link survives a draw.io round trip.
    pub fn set_link(&mut self, id: ElementId, target: Option<LinkTarget>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        if let Some(LinkTarget::Model(model) | LinkTarget::Element(model, _)) = &target {
            ensure_page(doc, model);
        }
        let link = target.map_or_else(String::new, |t| doc.refs().link_to(&t));
        doc.edit(tr!("inspector.link"), |diagram| {
            if let Some(element) = diagram.get_mut(id) {
                element.link = link;
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Opens the diagram one level below element `id`: the one the element already links to, or a new one made by
    /// [`cardinal_core::c4::zoom_in`] (whose boundary links back up) for C4 systems and containers, or by
    /// [`cardinal_core::dfd::explode`] for data flow processes. Returns whether the element has a level below to open.
    pub fn drill_down(&mut self, id: ElementId, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.doc() else { return false };
        let diagram = &doc.diagram;
        if !matches!(diagram.kind, DiagramKind::C4 | DiagramKind::Dfd) {
            return false;
        }
        if diagram.get(id).is_some_and(|e| !e.link.trim().is_empty()) {
            self.open_link(id, cx);
            return true;
        }
        let below = match diagram.kind {
            DiagramKind::Dfd => cardinal_core::dfd::explode(diagram, id).map(|b| (b, None)),
            _ => cardinal_core::c4::zoom_in(diagram, id).map(|(b, boundary)| (b, Some(boundary))),
        };
        let Some((mut below, back)) = below else {
            return false;
        };
        let Some(doc) = self.doc_mut() else {
            return false;
        };
        let parent = doc.active_model.clone();
        let parent_page = ensure_page(doc, &parent);
        if let Some(element) = back.and_then(|b| below.get_mut(b)) {
            element.link = page_link(&parent_page);
        }
        let mut target = None;
        doc.edit_project(|p| target = Some(p.add_model(below)));
        let Some(target) = target else { return false };
        doc.select(vec![id]);
        self.set_link(id, Some(LinkTarget::Model(target.clone())), cx);
        self.switch_model(&target, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use cardinal_core::refs::LinkTarget;
    use cardinal_core::{DiagramKind, ElementKind, Rect};
    use gpui::TestAppContext;

    use crate::commands::Cmd;
    use crate::shell::modal::tests::{settle, window};

    #[gpui::test]
    fn a_where_used_row_opens_the_linking_element_and_following_it_selects_the_target(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        let (sales, client, flow, pointer) = workspace.update(cx, |this, cx| {
            this.open_blank(DiagramKind::Conceptual, cx);
            let doc = this.doc_mut().unwrap();
            let sales = doc.active_model.clone();
            let client = doc.diagram.add(
                ElementKind::Entity,
                Rect::new(0.0, 0.0, 100.0, 50.0),
                "Client",
            );
            this.add_model(DiagramKind::Flowchart, cx);
            let doc = this.doc_mut().unwrap();
            let flow = doc.active_model.clone();
            let pointer =
                doc.diagram
                    .add(ElementKind::Text, Rect::new(0.0, 0.0, 100.0, 50.0), "Go");
            this.set_link(
                pointer,
                Some(LinkTarget::Element(sales.clone(), client)),
                cx,
            );
            this.switch_model(&sales, cx);
            (sales, client, flow, pointer)
        });
        settle(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.open_palette(window, cx));
        });
        settle(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.run_cmd(Cmd::WhereUsed(None), window, cx)
            })
        });
        settle(cx);
        cx.simulate_keystrokes("enter");
        settle(cx);
        workspace.update(cx, |this, cx| {
            let doc = this.doc().unwrap();
            assert_eq!(doc.active_model, flow);
            assert_eq!(doc.selection, vec![pointer]);
            this.open_link(pointer, cx);
            let doc = this.doc().unwrap();
            assert_eq!(doc.active_model, sales);
            assert_eq!(doc.selection, vec![client]);
        });
    }
}
