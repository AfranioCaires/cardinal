//! The drawers beside the tool rail, as the desktop's: the library of saved pieces of diagram, and the service
//! icons, which also bind a shape to its service.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use cardinal_core::project::IconProblem;
use cardinal_core::{layout, ElementId, ElementKind, IconQuery, Point};
use cardinal_editor::kinds::{self, Services};
use cardinal_editor::library::Item;
use cardinal_editor::services::{self, found, found_in_project, set_counts};
use cardinal_i18n::tr;
use cardinal_scene::scene::{self, Paint};
use cardinal_scene::services::{read_custom_icon, resolve, use_project_icons, Icon};
use serde::Serialize;

use super::desk::Tone;
use super::Board;
use crate::{palette, shapes, Shape};

/// The room a library item is drawn in, inside the 1 px border of its 72 by 52 preview, and the margin around the
/// drawing, as the desktop's library rows.
const THUMB: (f32, f32) = (70.0, 50.0);
const THUMB_MARGIN: f32 = 5.0;

/// The next number that tells one open board's own icons from another's; the icons are held once for the page.
static NEXT_BOARD: AtomicU64 = AtomicU64::new(1);

/// A number no other board of the page has.
pub(super) fn board_stamp() -> u64 {
    NEXT_BOARD.fetch_add(1, Ordering::Relaxed)
}

/// An icon of the drawer.
#[derive(Serialize, Debug, PartialEq)]
pub struct IconCell {
    id: String,
    label: String,
}

/// A chip of the drawer's set filter, with how many icons it holds for the search.
#[derive(Serialize, Debug, PartialEq)]
pub struct IconChip {
    label: String,
    count: usize,
    on: bool,
}

/// What the icons drawer shows for a search.
#[derive(Serialize, Debug)]
pub struct IconsSheet {
    chips: Vec<IconChip>,
    /// The open project's own icons, or `None` when their section is not shown.
    project: Option<Vec<IconCell>>,
    recent: Vec<IconCell>,
    cells: Vec<IconCell>,
    /// Nothing answers the search.
    none: bool,
    /// The words of the button that imports SVG files as the project's own icons.
    import: String,
    /// The note over the grid while it picks the service of a shape.
    picking: Option<String>,
}

/// A library item as the drawer lists it.
#[derive(Serialize, Debug)]
pub struct LibraryRow {
    name: String,
    /// `[ox, oy, zoom]` of the preview.
    view: [f32; 3],
    shapes: Vec<Shape>,
}

fn cell(icon: &Icon) -> IconCell {
    IconCell {
        id: icon.id().to_string(),
        label: icon.label().to_string(),
    }
}

/// The library items stored as `text`, the JSON the page keeps; none when it cannot be read.
fn items(text: &str) -> Vec<Item> {
    serde_json::from_str(text).unwrap_or_default()
}

impl Board {
    /// The drawers offered for the shown diagram, in rail order: `library`, then `icons` where services fit.
    pub fn drawers(&self) -> Vec<&'static str> {
        let icons = kinds::ui(self.doc.diagram.kind).services != Services::None;
        std::iter::once("library")
            .chain(icons.then_some("icons"))
            .collect()
    }

    /// The canvas point under the middle of the room the bars leave, in diagram coordinates.
    fn middle(&self) -> Point {
        let (top, bottom) = self.covered;
        self.to_diagram(Point::new(
            self.size.0 / 2.0,
            top + (self.size.1 - top - bottom) / 2.0,
        ))
    }

    /// The icons drawer for `query` in set `set` (0 for all, then the sets in chip order), with the icons placed
    /// last, `recent`, as ids.
    pub fn icons(&self, query: &str, set: usize, recent: &[String]) -> IconsSheet {
        self.own_icons();
        let query = IconQuery::new(query);
        let counts = set_counts(&query);
        let names = [
            tr!("side.icons_general").to_string(),
            "AWS".into(),
            "Azure".into(),
            "GCP".into(),
            "Kubernetes".into(),
            tr!("side.icons_brands").to_string(),
        ];
        let all = (
            tr!("side.icons_all").to_string(),
            counts.iter().sum::<usize>(),
        );
        let chips = std::iter::once(all)
            .chain(names.into_iter().zip(counts))
            .enumerate()
            .map(|(i, (label, count))| IconChip {
                label,
                count,
                on: i == set,
            })
            .collect();
        let browsing = query.is_empty() && set == 0;
        let mine: Vec<IconCell> = found_in_project(&query).iter().map(cell).collect();
        let cells: Vec<IconCell> = found(&query, set)
            .into_iter()
            .map(|icon| cell(&Icon::Bundled(icon)))
            .collect();
        let none = cells.is_empty() && (mine.is_empty() || set != 0);
        let recent = if browsing {
            recent
                .iter()
                .filter_map(|id| resolve(id))
                .map(|icon| cell(&icon))
                .collect()
        } else {
            Vec::new()
        };
        let picking = self.icon_target.and_then(|id| {
            let text = &self.doc.diagram.get(id)?.text;
            let name = text.lines().next().unwrap_or("");
            Some(tr!("side.icons_pick_for", name = name))
        });
        IconsSheet {
            chips,
            project: (set == 0 && (browsing || !mine.is_empty())).then_some(mine),
            recent,
            cells,
            none,
            picking,
            import: tr!("side.icons_import").to_string(),
        }
    }

    /// Makes this board's own icons the ones `custom/<name>` ids are drawn from.
    pub(super) fn own_icons(&self) {
        use_project_icons(self.stamp, self.doc.rev, &self.doc.project_ref().icons);
    }

    /// Adds the SVG files `names`, whose texts are `texts`, to the project's own icons in one change, and says why
    /// the first one that cannot be an icon was left out. Returns whether any was added.
    pub fn import_icons(&mut self, names: &[String], texts: Vec<String>) -> bool {
        let mut icons = Vec::new();
        let mut refused = None;
        for (file, text) in names.iter().zip(texts) {
            match read_custom_icon(file, text.into_bytes()) {
                Ok(icon) => icons.push(icon),
                Err(problem) => {
                    refused.get_or_insert((file, problem));
                }
            }
        }
        if let Some((file, problem)) = refused {
            let said = match problem {
                IconProblem::TooLarge => tr!("side.icons_too_large", file = file),
                IconProblem::NotSvg => tr!("side.icons_not_svg", file = file),
            };
            self.say(said, Tone::Error);
        }
        if icons.is_empty() || self.doc.read_only {
            return false;
        }
        self.doc.edit_project(|project| {
            for (name, svg) in icons {
                project.add_icon(&name, svg);
            }
        });
        self.prims = None;
        true
    }

    /// The SVG text icon `id` is drawn from.
    pub fn icon_svg(&self, id: &str) -> Option<String> {
        self.own_icons();
        resolve(id).map(|icon| icon.source().into_owned())
    }

    /// Adds icon `id` in the middle of the canvas, or binds it to the shape picking its service. Returns whether it
    /// added an element, whose name is then typed.
    pub fn insert_icon(&mut self, id: &str) -> bool {
        self.own_icons();
        let Some(icon) = resolve(id) else {
            return false;
        };
        self.prims = None;
        if let Some(target) = self.icon_target.take() {
            self.doc.edit(tr!("side.edit.bind_service"), |diagram| {
                services::bind(diagram, target, &icon);
            });
            self.doc.select(vec![target]);
            return false;
        }
        let at = self.middle();
        let layer = self.doc.layer;
        let mut made = None;
        self.doc.edit(tr!("side.edit.insert_icon"), |diagram| {
            made = services::place(diagram, &icon, at, layer);
        });
        self.doc.select(made.into_iter().collect());
        made.is_some()
    }

    /// Makes the icons drawer pick the service of shape `id`: the next icon chosen binds it.
    pub fn pick_service(&mut self, id: ElementId) {
        self.icon_target = Some(id);
    }

    pub fn cancel_pick_service(&mut self) {
        self.icon_target = None;
    }

    /// The library stored as `text`, each item with a preview drawn in the light or the dark theme.
    pub fn library_rows(&self, text: &str, dark: bool) -> Vec<LibraryRow> {
        items(text)
            .into_iter()
            .map(|item| {
                let diagram = item.diagram();
                let prims = scene::build(&diagram, &Paint::plain(palette(dark)));
                let rect = scene::bounds(&diagram);
                let zoom = ((THUMB.0 - THUMB_MARGIN * 2.0) / rect.w.max(1.0))
                    .min((THUMB.1 - THUMB_MARGIN * 2.0) / rect.h.max(1.0))
                    .min(1.0);
                let view = [
                    (THUMB.0 - rect.w * zoom) / 2.0 - rect.x * zoom,
                    (THUMB.1 - rect.h * zoom) / 2.0 - rect.y * zoom,
                    zoom,
                ];
                let mut images = HashMap::new();
                let shapes = shapes(
                    &prims,
                    scene::bounds_of(&diagram, &prims).inflate(1.0),
                    zoom,
                    &mut images,
                );
                LibraryRow {
                    name: item.name,
                    view,
                    shapes,
                }
            })
            .collect()
    }

    /// Adds a copy of item `index` of the library stored as `text` in the middle of the canvas, on the active layer,
    /// as one undo step, and selects it.
    pub fn insert_library(&mut self, text: &str, index: usize) -> bool {
        let Some(item) = items(text).into_iter().nth(index) else {
            return false;
        };
        let mid = self.middle();
        let size = layout::extent(&item.diagram()).unwrap_or_default();
        let (dx, dy) = (
            (mid.x - size.w / 2.0).round(),
            (mid.y - size.h / 2.0).round(),
        );
        let layer = self.doc.layer;
        let mut picked = Vec::new();
        self.doc.edit(tr!("side.edit.insert_item"), |diagram| {
            let fresh = layout::clone_remapped(&item.elements, diagram.next_id().0, dx, dy);
            picked = fresh
                .iter()
                .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))
                .filter(|e| e.owner.is_none() && e.parent.is_none())
                .map(|e| e.id)
                .collect();
            let ids: Vec<_> = fresh.iter().map(|e| e.id).collect();
            diagram.elements.extend(fresh.into_iter().map(|mut e| {
                e.layer = layer;
                e
            }));
            diagram.adopt(&ids);
        });
        self.doc.select(picked);
        self.prims = None;
        true
    }
}

#[cfg(test)]
mod tests;
