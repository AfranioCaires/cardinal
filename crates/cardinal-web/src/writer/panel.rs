//! What the page draws around the written text, by the rules of the desktop's paper view: the cover's texts typed
//! where the page draws them, the Properties and Comments panels, the Insert menu's diagram preview, pictures, links
//! and the page keys.

use cardinal_core::model::picture;
use cardinal_core::paper::{edit, Align, BlockId, BlockKind, Cover, Linked, Paper, Status};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::ModelId;
use cardinal_core::Picture;
use cardinal_editor::comments;
use cardinal_editor::kinds;
use cardinal_editor::writing::props::{self, Field, Follow, LinkTab};
use cardinal_editor::writing::LiveBlock;
use cardinal_i18n::tr;
use cardinal_paper::labels::status_label;
use cardinal_paper::{Aesthetic, CoverField, CoverKey, GhostShape};
use cardinal_sql::Dialect;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{hex, Boxed, PaperEditor, Writer};
use crate::{dark_sheet, diagram_art, json};

/// The alignments a diagram block offers in the Properties panel, in their order.
const DIAGRAM_ALIGNS: [Align; 3] = [Align::Start, Align::Center, Align::End];

/// What the box over cover text `key` reads in words, for a screen reader and as its field's name.
fn label_of(key: CoverKey) -> &'static str {
    match key {
        CoverKey::Title => tr!("paper.props.name"),
        CoverKey::Code => tr!("paper.props.code"),
        CoverKey::Version => tr!("paper.props.version"),
        CoverKey::Date => tr!("paper.props.date"),
        CoverKey::Status => tr!("paper.props.status"),
        CoverKey::Highlight => tr!("paper.props.highlight"),
    }
}

/// A cover text that is changed where the page draws it, in points of its page.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CoverText {
    pub key: &'static str,
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The size of its type, in points.
    pub size: f32,
    /// The stretch of its line, left and right, that takes a click.
    pub from: f32,
    pub to: f32,
    pub label: &'static str,
    /// Whether it is typed in the heavier weight of the title and the cover's figure.
    pub strong: bool,
}

/// A piece of what the page draws where an empty cover text would go.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "shape", rename_all = "camelCase")]
pub enum GhostPiece {
    #[serde(rename_all = "camelCase")]
    Text {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        text: String,
        family: String,
        weight: u16,
        tracking: f32,
        /// Whether the text goes here, rather than being only named here.
        value: bool,
    },
    Frame {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: String,
        width: f32,
        radius: f32,
    },
}

/// The place an empty cover text keeps: the box around its pieces, the place it is typed in, and its greys.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Ghost {
    pub key: &'static str,
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub place: CoverText,
    pub pieces: Vec<GhostPiece>,
    /// The grey it rests in, and the ink it takes with the pointer on it.
    pub rest: String,
    pub over: String,
    pub label: &'static str,
}

/// The cover texts of the laid-out pages, the places of the empty ones, and where each page's text column ends.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Covers {
    pub texts: Vec<CoverText>,
    pub ghosts: Vec<Ghost>,
    pub right: Vec<f32>,
    /// The statuses the cover's status offers, and the paper's.
    pub statuses: Vec<&'static str>,
    pub status: usize,
}

/// A choice of a menu: what it sets and what it reads.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// The model a block reads, as the Properties panel names it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Source {
    /// The kind's short name, such as `ER`; none when the project no longer has the model.
    pub chip: Option<&'static str>,
    pub name: String,
}

/// The Properties panel of the open paper: of the document, of the selected diagram, or of the selected live block.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Props {
    #[serde(rename_all = "camelCase")]
    Document {
        name: String,
        templates: Vec<Choice>,
        template: String,
        cover: usize,
        logo: Option<String>,
        aesthetics: Vec<Choice>,
        aesthetic: String,
        code: String,
        version: String,
        date: String,
        today: String,
        highlight: String,
        statuses: Vec<&'static str>,
        status: usize,
        diagrams: usize,
        tables: usize,
        images: usize,
        pages: usize,
    },
    #[serde(rename_all = "camelCase")]
    Diagram {
        /// The model the block shows, to open it.
        model: String,
        heading: String,
        source: Source,
        /// The area shown, as x, y, width and height in diagram units; none for the whole diagram.
        area: Option<[f32; 4]>,
        found: bool,
        models: Vec<Choice>,
        width: usize,
        align: Option<usize>,
        legend: String,
    },
    #[serde(rename_all = "camelCase")]
    Live {
        /// The model the block reads, to open it.
        model: String,
        title: String,
        /// The model it reads, when it reads one.
        source: Option<Source>,
        models: Vec<Choice>,
        /// The SQL dialects of a DDL block, the project's own first, and the one picked.
        dialects: Option<(Vec<String>, usize)>,
        found: bool,
        ddl: bool,
    },
}

/// A comment of the Comments panel.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Said {
    pub id: u32,
    pub author: String,
    pub when: String,
    pub text: String,
    pub resolved: bool,
}

/// A thread of the Comments panel: its first comment, the block it is pinned to and the replies.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    #[serde(flatten)]
    pub first: Said,
    pub block: Option<u32>,
    /// What the block is called, with the kind of its icon.
    pub anchor: Option<(String, &'static str)>,
    pub active: bool,
    pub replies: Vec<Said>,
}

/// The Comments panel of the open paper.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CommentsPanel {
    pub threads: Vec<Thread>,
    pub resolved: usize,
    /// What a comment posted now is pinned to, in words.
    pub target: Option<String>,
}

/// Where a link the page followed leads, for the page to say or open.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "to", rename_all = "camelCase")]
pub enum Followed {
    /// A block of this paper, now selected and marked.
    Block,
    /// Another paper of the project.
    Document { id: String },
    /// Nowhere: its label and its target as written.
    Broken { label: String, target: String },
}

/// The icon kind of block `kind`, as the comments name blocks.
fn block_icon(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading { .. } => "heading",
        BlockKind::Diagram { .. } => "network",
        BlockKind::Table { .. } => "table",
        BlockKind::Image { .. } => "image",
        BlockKind::Code { .. } => "code",
        _ => "file-text",
    }
}

fn cover_text(field: &CoverField, span: (f32, f32)) -> CoverText {
    CoverText {
        key: field.key.slug(),
        page: field.page,
        x: field.x,
        y: field.y,
        w: field.w,
        h: field.h,
        size: field.size,
        from: span.0,
        to: span.1,
        label: label_of(field.key),
        strong: matches!(field.key, CoverKey::Title | CoverKey::Highlight),
    }
}

impl PaperEditor {
    fn today_label(&self) -> String {
        props::date_label(self.today)
    }

    /// The cover texts of the laid-out pages and the places of the empty ones.
    pub fn covers(&self) -> Covers {
        let right: Vec<f32> = self.sizes.iter().map(|(w, _)| w - self.margins.0).collect();
        let texts = self
            .covers
            .iter()
            .filter(|field| Field::of_cover(field.key).is_some() || field.key == CoverKey::Status)
            .map(|field| {
                let page_w = self.sizes.get(field.page).map_or(0.0, |size| size.0);
                let column = (page_w - self.margins.0, page_w - self.margins.0);
                let span = match field.key {
                    CoverKey::Title => {
                        let on_page: Vec<CoverField> = self
                            .covers
                            .iter()
                            .filter(|other| other.page == field.page)
                            .copied()
                            .collect();
                        props::title_span(field, &on_page, (page_w - column.1, column.1))
                    }
                    _ => (field.x, field.x + field.w),
                };
                cover_text(field, span)
            })
            .collect();
        let mut ghosts = Vec::new();
        for key in CoverKey::ALL {
            let pages: Vec<usize> = self
                .ghosts
                .iter()
                .filter(|ghost| ghost.field.key == key)
                .map(|ghost| ghost.field.page)
                .collect();
            for page in pages
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
            {
                let pieces: Vec<_> = self
                    .ghosts
                    .iter()
                    .filter(|ghost| ghost.field.key == key && ghost.field.page == page)
                    .collect();
                let target = pieces.iter().find_map(|ghost| match ghost.shape {
                    GhostShape::Text {
                        value: true,
                        ground,
                        ..
                    } => Some((ghost.field, ground)),
                    _ => None,
                });
                let bounds = pieces
                    .iter()
                    .map(|g| {
                        (
                            g.field.x,
                            g.field.y,
                            g.field.x + g.field.w,
                            g.field.y + g.field.h,
                        )
                    })
                    .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
                let (Some((place, ground)), Some((left, top, right, bottom))) = (target, bounds)
                else {
                    continue;
                };
                let (rest, over) = props::ghost_inks(ground);
                ghosts.push(Ghost {
                    key: key.slug(),
                    page,
                    x: left,
                    y: top,
                    w: right - left,
                    h: bottom - top,
                    place: cover_text(&place, (place.x, place.x + place.w)),
                    pieces: pieces
                        .iter()
                        .map(|ghost| {
                            let field = ghost.field;
                            match &ghost.shape {
                                GhostShape::Text {
                                    text,
                                    family,
                                    weight,
                                    tracking,
                                    value,
                                    ..
                                } => GhostPiece::Text {
                                    x: field.x,
                                    y: field.y,
                                    w: field.w,
                                    h: field.h,
                                    size: field.size,
                                    text: text.clone(),
                                    family: family.clone(),
                                    weight: *weight,
                                    tracking: *tracking,
                                    value: *value,
                                },
                                GhostShape::Frame {
                                    color,
                                    width,
                                    radius,
                                } => GhostPiece::Frame {
                                    x: field.x,
                                    y: field.y,
                                    w: field.w,
                                    h: field.h,
                                    color: hex(*color),
                                    width: *width,
                                    radius: radius.min(field.h / 2.0),
                                },
                            }
                        })
                        .collect(),
                    rest: hex(rest),
                    over: hex(over),
                    label: label_of(key),
                });
            }
        }
        let status = self
            .paper()
            .map_or(Status::Draft, |paper| paper.props.status);
        Covers {
            texts,
            ghosts,
            right,
            statuses: Status::ALL.into_iter().map(status_label).collect(),
            status: Status::ALL
                .iter()
                .position(|choice| *choice == status)
                .unwrap_or_default(),
        }
    }

    /// What cover text `key` (its slug) shows now, for the box typed over it.
    pub fn cover_value(&self, key: &str) -> String {
        let (Some(key), Some(paper)) = (CoverKey::from_slug(key), self.paper()) else {
            return String::new();
        };
        props::cover_text(paper, key, &self.today_label())
    }

    /// Takes what was typed over cover text `key` into the paper, as one undo step when it changed.
    pub fn set_cover(&mut self, key: &str, typed: &str) -> bool {
        let today = self.today_label();
        let changed = CoverKey::from_slug(key)
            .zip(self.paper())
            .and_then(|(key, paper)| props::typed_over(paper, key, typed, &today));
        match changed {
            Some((field, value)) => self.set_field(field, value),
            None => false,
        }
    }

    fn set_field(&mut self, field: Field, value: String) -> bool {
        if !self
            .paper()
            .is_some_and(|paper| field.changes(paper, &value))
        {
            return false;
        }
        let label = if field == Field::Name {
            tr!("paper.edit.rename")
        } else {
            tr!("paper.edit.props")
        };
        self.step(label, |paper| field.set(paper, value)).is_some()
    }

    fn set_props(&mut self, change: impl FnOnce(&mut Paper)) -> bool {
        self.step(tr!("paper.edit.props"), change).is_some()
    }

    /// The Properties panel for what is selected now.
    pub fn props(&self) -> Option<Props> {
        let paper = self.paper()?;
        let block = self.selected_block();
        match block.map(|b| (&b.kind, b.id, b.align)) {
            Some((BlockKind::Diagram { model, width, crop }, id, align)) => {
                Some(self.diagram_props(paper, model, *width, *crop, align, id))
            }
            Some((kind, _, _)) => self
                .live_props(kind)
                .or_else(|| Some(self.document_props(paper))),
            None => Some(self.document_props(paper)),
        }
    }

    fn models(&self, kinds: &[cardinal_core::DiagramKind]) -> Vec<Choice> {
        self.doc
            .models()
            .into_iter()
            .filter(|(_, kind, _)| kinds.is_empty() || kinds.contains(kind))
            .map(|(id, _, name)| Choice {
                value: id.0,
                label: name,
            })
            .collect()
    }

    fn source(&self, model: &ModelId) -> Source {
        let card = self.doc.models().into_iter().find(|(id, _, _)| id == model);
        match card {
            Some((_, kind, name)) => Source {
                chip: Some((kinds::ui(kind).chip)()),
                name,
            },
            None if model.0.is_empty() => Source {
                chip: None,
                name: tr!("paper.props.no_link").to_string(),
            },
            None => Source {
                chip: None,
                name: tr!("paper.missing_diagram").to_string(),
            },
        }
    }

    fn document_props(&self, paper: &Paper) -> Props {
        let language = cardinal_i18n::language();
        let templates: Vec<Choice> = cardinal_paper::builtin_template_titles(language)
            .into_iter()
            .map(|(value, label)| Choice { value, label })
            .collect();
        let template = templates
            .iter()
            .find(|choice| choice.value == paper.props.template)
            .map(|choice| choice.label.clone())
            .unwrap_or_default();
        let aesthetics = Aesthetic::builtin_slugs()
            .filter_map(|slug| {
                let aesthetic = Aesthetic::builtin(slug)?.ok()?;
                Some(Choice {
                    value: slug.to_string(),
                    label: props::aesthetic_label(slug, &aesthetic.name).to_string(),
                })
            })
            .collect();
        let counts = paper.counts(self.doc.project_ref());
        let props = &paper.props;
        Props::Document {
            name: paper.name.clone(),
            templates,
            template,
            cover: usize::from(props.cover == Cover::Dark),
            logo: props.logo.as_ref().map(|_| {
                Some(props.logo_name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| tr!("paper.props.logo").to_string())
            }),
            aesthetics,
            aesthetic: Some(props.aesthetic.as_str())
                .filter(|slug| !slug.is_empty())
                .unwrap_or(cardinal_paper::labels::DEFAULT_AESTHETIC)
                .to_string(),
            code: props.code.clone(),
            version: props.version.clone(),
            date: props.date.clone(),
            today: self.today_label(),
            highlight: props.highlight.clone(),
            statuses: Status::ALL.into_iter().map(status_label).collect(),
            status: Status::ALL
                .iter()
                .position(|status| *status == props.status)
                .unwrap_or_default(),
            diagrams: counts.diagrams,
            tables: counts.tables,
            images: counts.images,
            pages: self.sizes.len(),
        }
    }

    fn diagram_props(
        &self,
        paper: &Paper,
        model: &ModelId,
        width: f32,
        crop: DiagramCrop,
        align: Align,
        block: BlockId,
    ) -> Props {
        let project = self.doc.project_ref();
        let caption = paper.diagram_caption(project, block);
        let heading = match caption {
            Some((n, _)) => tr!("paper.props.diagram_n", n = n),
            None => tr!("paper.diagram").to_string(),
        };
        let found = !model.0.is_empty()
            && matches!(
                cardinal_core::paper::linked(project, model),
                Linked::Found(_)
            );
        Props::Diagram {
            model: model.0.clone(),
            heading,
            source: self.source(model),
            area: match crop {
                DiagramCrop::Whole => None,
                DiagramCrop::Area(area) => Some([area.x, area.y, area.w, area.h].map(f32::round)),
            },
            found,
            models: self.models(&[]),
            width: props::width_choice(width),
            align: DIAGRAM_ALIGNS.iter().position(|a| *a == align),
            legend: caption
                .map(|(n, name)| format!("{} {n} — {name}", tr!("paper.diagram")))
                .unwrap_or_default(),
        }
    }

    fn live_props(&self, kind: &BlockKind) -> Option<Props> {
        let (live, model) = LiveBlock::of(kind)?;
        let reads = live.reads();
        let found = match cardinal_core::paper::linked(self.doc.project_ref(), &model) {
            Linked::Found(found) => reads.contains(&found.diagram.kind),
            Linked::Missing => false,
        };
        let dialects = match kind {
            BlockKind::Ddl { dialect, .. } => {
                let current = Dialect::from_name(dialect);
                let names = std::iter::once(tr!("paper.block.project_dialect").to_string())
                    .chain(Dialect::ALL.into_iter().map(|d| d.label().to_string()))
                    .collect();
                let index = current
                    .and_then(|d| Dialect::ALL.iter().position(|other| *other == d))
                    .map_or(0, |i| i + 1);
                Some((names, index))
            }
            _ => None,
        };
        Some(Props::Live {
            model: model.0.clone(),
            title: live.title().to_string(),
            source: (!reads.is_empty()).then(|| self.source(&model)),
            models: self.models(reads),
            dialects,
            found: reads.is_empty() || found,
            ddl: found && live == LiveBlock::Ddl,
        })
    }

    /// Sets property `name` of the paper or of the selected block to `value`, as one undo step. Returns whether the
    /// paper changed.
    pub fn set_prop(&mut self, name: &str, value: &str) -> bool {
        let field = match name {
            "name" => Some(Field::Name),
            "code" => Some(Field::Code),
            "version" => Some(Field::Version),
            "date" => Some(Field::Date),
            "highlight" => Some(Field::Highlight),
            _ => None,
        };
        if let Some(field) = field {
            return self.set_field(field, value.trim().to_string());
        }
        let block = self.selected;
        let index = value.parse::<usize>().ok();
        match (name, block) {
            ("template", _) => {
                let slug = value.to_string();
                self.set_props(|paper| paper.props.template = slug)
            }
            ("cover", _) => {
                let cover = if value == "1" {
                    Cover::Dark
                } else {
                    Cover::Light
                };
                self.set_props(|paper| paper.props.cover = cover)
            }
            ("aesthetic", _) => {
                let slug = value.to_string();
                self.set_props(|paper| paper.props.aesthetic = slug)
            }
            ("status", _) => {
                let Some(status) = index.and_then(|i| Status::ALL.get(i).copied()) else {
                    return false;
                };
                self.set_props(|paper| paper.props.status = status)
            }
            ("logo", _) => self.set_props(|paper| {
                paper.props.logo = None;
                paper.props.logo_name.clear();
            }),
            ("width", Some(block)) => {
                let Some(width) = index.and_then(|i| props::WIDTHS.get(i).copied()) else {
                    return false;
                };
                self.step(tr!("paper.edit.width"), |paper| {
                    edit::set_width(paper, block, width)
                })
                .unwrap_or(false)
            }
            ("align", Some(block)) => {
                let Some(align) = index.and_then(|i| DIAGRAM_ALIGNS.get(i).copied()) else {
                    return false;
                };
                self.step(tr!("paper.edit.align"), |paper| {
                    edit::set_align(paper, block, align)
                })
                .unwrap_or(false)
            }
            ("model", Some(block)) => {
                let model = ModelId(value.to_string());
                self.step(tr!("paper.block.edit_origin"), |paper| {
                    edit::set_model(paper, block, model)
                })
                .unwrap_or(false)
            }
            ("dialect", Some(block)) => {
                let name = index
                    .and_then(|i| i.checked_sub(1))
                    .and_then(|i| Dialect::ALL.get(i))
                    .map(|d| d.name())
                    .unwrap_or_default();
                self.step(tr!("paper.block.edit_dialect"), |paper| {
                    edit::set_dialect(paper, block, name)
                })
                .unwrap_or(false)
            }
            ("crop", Some(block)) => {
                let crop = if value == "1" {
                    let Some(paper) = self.paper() else {
                        return false;
                    };
                    props::starting_area(paper, self.doc.project_ref(), block)
                } else {
                    DiagramCrop::Whole
                };
                self.set_crop(block, crop)
            }
            ("area", Some(block)) => {
                let typed: Vec<&str> = value.split(',').collect();
                let [x, y, w, h] = typed.as_slice() else {
                    return false;
                };
                let Some(area) = props::typed_area([x, y, w, h]) else {
                    return false;
                };
                let unchanged = self.selected_block().is_some_and(|b| {
                    matches!(&b.kind, BlockKind::Diagram { crop, .. } if *crop == DiagramCrop::Area(area))
                });
                !unchanged && self.set_crop(block, DiagramCrop::Area(area))
            }
            ("unlink", Some(block)) => self.unlink(block),
            ("remove", Some(block)) => {
                self.step(tr!("paper.edit.remove"), |paper| {
                    edit::remove_block(paper, block)
                });
                self.selected = None;
                true
            }
            _ => false,
        }
    }

    fn set_crop(&mut self, block: BlockId, crop: DiagramCrop) -> bool {
        self.step(tr!("paper.block.edit_crop"), |paper| {
            edit::set_crop(paper, block, crop)
        })
        .unwrap_or(false)
    }

    /// Replaces diagram block `block` with a still picture of the diagram as it is now, which no longer follows it.
    fn unlink(&mut self, block: BlockId) -> bool {
        let project = self.doc.project_ref();
        let Some(paper) = self.paper() else {
            return false;
        };
        let Some(BlockKind::Diagram { model, crop, .. }) = paper.block(block).map(|b| &b.kind)
        else {
            return false;
        };
        let Some(svg) = diagram_art(project, false)(model, crop) else {
            return false;
        };
        let caption = paper
            .diagram_caption(project, block)
            .map(|(_, name)| name.to_string())
            .unwrap_or_default();
        let picture = Picture::from_bytes("image/svg+xml", &svg);
        self.step(tr!("paper.edit.unlink"), |paper| {
            edit::unlink_diagram(paper, block, picture, &caption)
        })
        .unwrap_or(false)
    }

    /// The DDL the selected DDL block shows, in its dialect, else the project's, else PostgreSQL's.
    pub fn block_ddl(&self) -> Option<String> {
        let project = self.doc.project_ref();
        let BlockKind::Ddl { model, dialect } = &self.selected_block()?.kind else {
            return None;
        };
        let found = project.model(model)?;
        let own = project
            .settings
            .get(cardinal_paper::SQL_TARGET_SETTING)
            .and_then(|value| value.as_str())
            .and_then(Dialect::from_name);
        let dialect = Dialect::from_name(dialect)
            .or(own)
            .unwrap_or(Dialect::PostgreSql);
        Some(cardinal_sql::generate(&found.diagram, dialect, &Default::default()).text)
    }

    /// Makes image `bytes`, picked from file `name`, the cover's logo. False when it is no picture.
    pub fn set_logo(&mut self, name: &str, bytes: &[u8]) -> bool {
        let Some(mime) = picture::sniff(bytes).or_else(|| picture::mime_of_path(name)) else {
            return false;
        };
        let (picture, name) = (Picture::from_bytes(mime, bytes), name.to_string());
        self.set_props(|paper| {
            paper.props.logo = Some(picture);
            paper.props.logo_name = name;
        })
    }

    /// Puts image `bytes`, picked from file `name`, in the paper where the Insert menu puts a block. False when it
    /// is no picture.
    pub fn insert_picture(&mut self, name: &str, bytes: &[u8]) -> bool {
        let Some(mime) = picture::sniff(bytes).or_else(|| picture::mime_of_path(name)) else {
            return false;
        };
        let kind = BlockKind::Image {
            picture: Picture::from_bytes(mime, bytes),
            caption: String::new(),
        };
        let after = self.selected;
        let made = self.step(tr!("paper.edit.insert"), |paper| {
            edit::insert_block(paper, after, kind)
        });
        self.select(None);
        self.selected = made.or(self.selected);
        true
    }

    /// Cover page of the paper drawn in aesthetic `slug`, as SVG, for the aesthetic cards.
    pub fn aesthetic_cover(&self, slug: &str) -> Option<String> {
        let mut sample = props::aesthetic_sample(self.paper()?);
        sample.props.aesthetic = slug.to_string();
        let project = cardinal_core::project::Project::new(sample.name.clone());
        let sheet = self.dark.then(dark_sheet);
        let art = diagram_art(&project, self.dark);
        let markup =
            cardinal_paper::labels::markup_with(&sample, &project, sheet.as_deref(), &art)?;
        cardinal_paper::compile(&markup, self.today).ok()?.svg(0)
    }

    /// The Insert menu's preview of model `model`: the diagram as SVG and its counts in words.
    pub fn preview(&self, model: &str) -> Option<(String, String)> {
        let project = self.doc.project_ref();
        let model = ModelId(model.to_string());
        let diagram = &project.model(&model)?.diagram;
        let lines = diagram.elements.iter().filter(|e| e.kind.is_line()).count();
        let shapes = diagram.elements.len() - lines;
        let svg = diagram_art(project, self.dark)(&model, &DiagramCrop::Whole)?;
        Some((
            String::from_utf8(svg).ok()?,
            tr!("start.peek.counts", shapes = shapes, links = lines),
        ))
    }

    /// Which diagram block of the paper already shows model `model`, as "Diagram n".
    pub fn used_as(&self, model: &ModelId) -> Option<String> {
        let paper = self.paper()?;
        let project = self.doc.project_ref();
        paper.blocks.iter().find_map(|b| match &b.kind {
            BlockKind::Diagram { model: linked, .. } if linked == model => paper
                .diagram_number(project, b.id)
                .map(|n| tr!("paper.props.diagram_n", n = n)),
            _ => None,
        })
    }

    /// Dragging a side handle of the selected diagram to `fraction` of the text column: the nearest width choice.
    pub fn drag_width(&mut self, fraction: f32) -> bool {
        let Some(block) = self.selected else {
            return false;
        };
        let width = props::nearest_width(fraction);
        let same = self
            .selected_block()
            .is_some_and(|b| matches!(b.kind, BlockKind::Diagram { width: now, .. } if (now - width).abs() < 0.01));
        !same
            && self
                .step(tr!("paper.edit.width"), |paper| {
                    edit::set_width(paper, block, width)
                })
                .unwrap_or(false)
    }

    /// Page Up or Page Down: the caret to (`x`, `y`) points of page `page`, where the view put the point it was at,
    /// keeping the column a run of Up and Down keeps.
    pub fn page_to(&mut self, page: usize, x: f32, y: f32, extend: bool) {
        let Some(selection) = self.caret() else {
            return;
        };
        let goal = self
            .goal_x
            .or_else(|| self.map.caret(&selection.focus).map(|rect| rect.x))
            .unwrap_or(x);
        let Some(to) = self.map.position_at(page, goal, y) else {
            return;
        };
        let moved = if extend {
            cardinal_core::paper::selection::Selection {
                anchor: selection.anchor,
                focus: to,
            }
        } else {
            cardinal_core::paper::selection::Selection::caret(to)
        };
        self.select(Some(moved));
        self.goal_x = Some(goal);
    }

    /// Follows the link under (`x`, `y`) points of page `page`: selects and marks a heading or figure of this paper
    /// (remembering where it was followed from), or says where else it leads. `None` when there is no link there.
    pub fn follow_at(&mut self, page: usize, x: f32, y: f32) -> Option<Followed> {
        let position = self.map.position_at(page, x, y)?;
        let block = position.target.block();
        let follow = props::follow(
            self.paper()?,
            self.doc.project_ref(),
            block,
            Some(position.offset),
        )?;
        Some(match follow {
            Follow::Block(target) => {
                self.back = Some(block);
                self.mark_block(target);
                Followed::Block
            }
            Follow::Document(id) => Followed::Document { id: id.0 },
            Follow::Broken {
                full,
                label,
                target,
            } => {
                self.broken = Some((block, full, label.clone()));
                Followed::Broken { label, target }
            }
        })
    }

    /// Turns the broken link last followed back into its words.
    pub fn remove_broken(&mut self) -> bool {
        let Some((block, full, label)) = self.broken.take() else {
            return false;
        };
        let plain = self
            .paper()
            .and_then(|p| p.block(block))
            .and_then(|b| b.kind.text())
            .and_then(|text| props::unlinked(text, &full, &label));
        let Some(plain) = plain else {
            return false;
        };
        self.step(tr!("paper.link.remove"), |paper| {
            edit::set_text(paper, block, &plain)
        })
        .unwrap_or(false)
    }

    /// Opens the choice of a link's target for the words selected in one block, or for the broken link last
    /// followed with `broken`. Returns the words the link will show, or `None` when there is nothing to link.
    pub fn start_link(&mut self, broken: bool) -> Option<String> {
        let (block, range, label) = if broken {
            self.broken.take()?
        } else {
            let block = self.writing_block()?;
            let range = self.block_range().filter(|range| !range.is_empty())?;
            let label = self
                .paper()?
                .block(block)?
                .kind
                .text()?
                .get(range.clone())?
                .to_string();
            (block, range, label)
        };
        self.linking = Some((block, range, label.clone()));
        Some(label)
    }

    /// The targets of tab `tab` (0 figures, 1 sections, 2 documents) whose name holds `query`: target, name, hint
    /// and chip each.
    pub fn link_options(
        &self,
        tab: usize,
        query: &str,
    ) -> Vec<(String, String, String, Option<&'static str>)> {
        let (Some(paper), Some(tab)) = (self.paper(), LinkTab::ALL.get(tab)) else {
            return Vec::new();
        };
        props::link_options(paper, self.doc.project_ref(), *tab, query)
            .into_iter()
            .map(|option| (option.target, option.name, option.hint, option.tag))
            .collect()
    }

    /// Writes the link to `target` over the words of the open choice, as one undo step.
    pub fn apply_link(&mut self, target: &str) -> bool {
        let Some((block, range, label)) = self.linking.take() else {
            return false;
        };
        let linked = self
            .paper()
            .and_then(|p| p.block(block))
            .and_then(|b| b.kind.text())
            .and_then(|text| {
                let after = text.len().saturating_sub(range.end);
                props::linked(text, &range, &label, target).map(|linked| (linked, after))
            });
        let Some((linked, after)) = linked else {
            return false;
        };
        let end = linked.len().saturating_sub(after);
        let done = self
            .step(tr!("paper.link.edit"), |paper| {
                edit::set_text(paper, block, &linked)
            })
            .unwrap_or(false);
        self.edit_block(block, Some(end));
        done
    }

    /// Selects block `target` and marks it for the page to scroll to and flash.
    fn mark_block(&mut self, target: BlockId) {
        self.select(None);
        self.selected = Some(target);
        self.flash = Some(target);
    }

    /// Goes back to the paragraph a followed link was in. Returns whether there was one.
    pub fn go_back(&mut self) -> bool {
        let Some(origin) = self.back.take() else {
            return false;
        };
        self.flash = None;
        self.select(None);
        self.selected = Some(origin);
        true
    }

    /// The box of the block last marked, for the page to scroll to and flash once; taking it clears it.
    pub fn take_flash(&mut self) -> Option<Boxed> {
        let block = self.flash.take()?;
        self.block_box(block)
    }

    /// The box the selected block takes on its page.
    pub fn block_box(&self, block: BlockId) -> Option<Boxed> {
        let rect =
            cardinal_editor::writing::block_rect(&self.marks, &self.sizes, self.margins, block)?;
        Some(Boxed {
            page: rect.page,
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        })
    }

    /// The Comments panel, its times said as of `now` in Unix seconds.
    pub fn comments(&self, show_resolved: bool, now: u64) -> CommentsPanel {
        let project = self.doc.project_ref();
        let paper = self.paper();
        let threads = comments::paper_threads(&self.doc, show_resolved);
        let said = |comment: &cardinal_core::project::Comment| Said {
            id: comment.id,
            author: if comment.author.is_empty() {
                tr!("comments.anonymous").to_string()
            } else {
                comment.author.clone()
            },
            when: comments::when(&comment.created, now),
            text: comment.text.clone(),
            resolved: comment.resolved,
        };
        let shown = threads
            .shown
            .iter()
            .filter_map(|id| project.comments.iter().find(|c| c.id == *id))
            .map(|thread| {
                let anchor = thread.block.zip(paper).and_then(|(block, paper)| {
                    let kind = paper.block(block)?.kind.clone();
                    Some((props::block_label(paper, project, block), block_icon(&kind)))
                });
                Thread {
                    first: said(thread),
                    block: thread.block.map(|b| b.0),
                    anchor,
                    active: thread.block.is_some()
                        && thread.block == self.selected
                        && !thread.resolved,
                    replies: comments::replies(&self.doc, thread.id)
                        .into_iter()
                        .map(said)
                        .collect(),
                }
            })
            .collect();
        CommentsPanel {
            threads: shown,
            resolved: threads.resolved,
            target: self
                .selected
                .zip(paper)
                .map(|(block, paper)| props::block_label(paper, project, block)),
        }
    }

    /// Runs `op` of the Comments panel on comment `id`: `post` (a reply to `id` when it is not 0, else pinned to the
    /// selected block), `resolve`, `reopen`, `delete` or `select` (its block). Returns whether anything changed.
    pub fn comment(&mut self, op: &str, id: u32, text: &str, author: &str, now: u64) -> bool {
        match op {
            "post" => {
                let reply_to = (id != 0).then_some(id);
                let block = self.selected.filter(|_| reply_to.is_none());
                let before = self.doc.project_ref().comments.len();
                comments::post_on_block(
                    &mut self.doc,
                    text,
                    author,
                    reply_to,
                    block,
                    comments::rfc3339(now),
                );
                self.doc.project_ref().comments.len() != before
            }
            "resolve" => {
                comments::edit(&mut self.doc, id, |c| c.resolved = true);
                true
            }
            "reopen" => {
                comments::edit(&mut self.doc, id, |c| c.resolved = false);
                true
            }
            "delete" => {
                comments::delete(&mut self.doc, id);
                true
            }
            "select" => {
                let block = self
                    .doc
                    .project_ref()
                    .comments
                    .iter()
                    .find(|c| c.id == id)
                    .and_then(|c| c.block);
                if let Some(block) = block {
                    self.select(None);
                    self.selected = Some(block);
                }
                block.is_some()
            }
            _ => false,
        }
    }

    /// The numbered pins the comments put beside their blocks: the number, the page and the block's top, in points.
    pub fn pins(&self) -> Vec<(usize, usize, f32, u32)> {
        let project = self.doc.project_ref();
        let threads = comments::paper_threads(&self.doc, false);
        threads
            .shown
            .iter()
            .filter_map(|id| project.comments.iter().find(|c| c.id == *id)?.block)
            .enumerate()
            .filter_map(|(index, block)| {
                let mark = self.marks.iter().find(|m| m.block == block)?;
                Some((index + 1, mark.page, mark.y, block.0))
            })
            .collect()
    }
}

#[wasm_bindgen]
impl Writer {
    /// The input method's composition is `text` now; with `done` it ends.
    pub fn compose(&mut self, text: &str, done: bool) {
        self.0.compose(text, done);
    }

    /// JSON of the cover texts to type over and the places of the empty ones.
    pub fn covers(&self) -> Result<String, JsError> {
        json(&self.0.covers())
    }

    pub fn cover_value(&self, key: &str) -> String {
        self.0.cover_value(key)
    }

    pub fn set_cover(&mut self, key: &str, typed: &str) -> bool {
        self.0.set_cover(key, typed)
    }

    /// JSON of the Properties panel.
    pub fn props(&self) -> Result<String, JsError> {
        json(&self.0.props())
    }

    pub fn set_prop(&mut self, name: &str, value: &str) -> bool {
        self.0.set_prop(name, value)
    }

    pub fn set_logo(&mut self, name: &str, bytes: &[u8]) -> bool {
        self.0.set_logo(name, bytes)
    }

    pub fn block_ddl(&self) -> Option<String> {
        self.0.block_ddl()
    }

    pub fn insert_picture(&mut self, name: &str, bytes: &[u8]) -> bool {
        self.0.insert_picture(name, bytes)
    }

    pub fn aesthetic_cover(&self, slug: &str) -> Option<String> {
        self.0.aesthetic_cover(slug)
    }

    /// JSON `[svg, counts]` of the Insert menu's preview of model `model`, or `null`.
    pub fn preview(&self, model: &str) -> Result<String, JsError> {
        json(&self.0.preview(model))
    }

    pub fn drag_width(&mut self, fraction: f32) -> bool {
        self.0.drag_width(fraction)
    }

    pub fn page_to(&mut self, page: usize, x: f32, y: f32, extend: bool) {
        self.0.page_to(page, x, y, extend);
    }

    /// JSON of where the link under the point leads, or `null` when there is none.
    pub fn follow_at(&mut self, page: usize, x: f32, y: f32) -> Result<String, JsError> {
        json(&self.0.follow_at(page, x, y))
    }

    pub fn remove_broken(&mut self) -> bool {
        self.0.remove_broken()
    }

    /// The words the link will show, or `undefined` when there is nothing to link.
    pub fn start_link(&mut self, broken: bool) -> Option<String> {
        self.0.start_link(broken)
    }

    /// JSON `[target, name, hint, chip]` of the targets of tab `tab` whose name holds `query`.
    pub fn link_options(&self, tab: usize, query: &str) -> Result<String, JsError> {
        json(&self.0.link_options(tab, query))
    }

    pub fn apply_link(&mut self, target: &str) -> bool {
        self.0.apply_link(target)
    }

    pub fn tab_labels() -> Vec<String> {
        LinkTab::ALL
            .iter()
            .map(|tab| tab.label().to_string())
            .collect()
    }

    pub fn go_back(&mut self) -> bool {
        self.0.go_back()
    }

    /// JSON of the box of the block a followed link marked, once, or `null`.
    pub fn take_flash(&mut self) -> Result<String, JsError> {
        json(&self.0.take_flash())
    }

    /// JSON of the Comments panel.
    pub fn comments(&self, show_resolved: bool, now: f64) -> Result<String, JsError> {
        json(&self.0.comments(show_resolved, now.max(0.0) as u64))
    }

    pub fn comment(&mut self, op: &str, id: u32, text: &str, author: &str, now: f64) -> bool {
        self.0.comment(op, id, text, author, now.max(0.0) as u64)
    }

    /// JSON of the comment pins: `[number, page, y, block]` each.
    pub fn pins(&self) -> Result<String, JsError> {
        json(&self.0.pins())
    }
}
