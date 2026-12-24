//! Large `.cardinal` projects that load the app for the performance QA.
//!
//! Every project is built through the engine's own edits, so it holds what the editor would make, and everything is
//! derived from fixed seeds: running the generator twice writes the same files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use cardinal_core::edit;
use cardinal_core::paper::{Block, BlockId, BlockKind};
use cardinal_core::presentation::{
    edit as slides, DiagramCrop, Presentation, SlideDiagram, SlideLayout,
};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{
    extra, format, shapes, Diagram, DiagramKind, Element, ElementId, ElementKind, Field, Line,
    Picture, Point, Rect, Table,
};

/// The files [`write_all`] makes, in the order it makes them.
pub const FILES: [&str; 7] = [
    "logical-300.cardinal",
    "flowchart-800.cardinal",
    "flowchart-5000.cardinal",
    "architecture-300.cardinal",
    "multi-project.cardinal",
    "lists-500.cardinal",
    "board-images.cardinal",
];

/// Bundled service icons the architecture diagram draws, as `set/name`.
pub const SERVICE_ICONS: [&str; 24] = [
    "aws/ec2",
    "aws/s3",
    "aws/lambda",
    "aws/rds",
    "aws/dynamodb",
    "aws/sqs",
    "aws/sns",
    "aws/cloudfront",
    "aws/api-gateway",
    "aws/eks",
    "aws/ecs",
    "aws/elasticache",
    "aws/kinesis-data-streams",
    "aws/cognito",
    "aws/route-53",
    "aws/vpc",
    "aws/iam",
    "aws/kms",
    "aws/cloudwatch",
    "aws/step-functions",
    "aws/eventbridge",
    "aws/redshift",
    "aws/opensearch",
    "aws/waf",
];

/// A small deterministic generator of numbers, so the projects do not change between runs.
struct Sequence(u64);

impl Sequence {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % limit.max(1)
    }
}

fn grid(index: usize, columns: usize, step: (f32, f32)) -> Point {
    Point::new(
        (index % columns) as f32 * step.0 + 100.0,
        (index / columns) as f32 * step.1 + 100.0,
    )
}

fn columns_for(count: usize) -> usize {
    ((count as f64).sqrt().ceil() as usize).max(1)
}

fn shape_def(id: &str) -> Result<&'static shapes::ShapeDef, String> {
    shapes::def(id).ok_or_else(|| format!("the shape {id} is not in the catalogue"))
}

/// A logical model of `tables` tables of six columns each, joined by `relations` foreign keys.
pub fn logical_model(name: &str, tables: usize, relations: usize) -> Result<Diagram, String> {
    let mut diagram = Diagram::new(DiagramKind::Logical, name);
    let columns = columns_for(tables);
    let mut ids: Vec<ElementId> = Vec::with_capacity(tables);
    for index in 0..tables {
        let fields = ["id", "name", "code", "created_at", "status", "notes"]
            .iter()
            .enumerate()
            .map(|(column, field)| Field {
                name: (*field).into(),
                data_type: if column == 0 {
                    "INTEGER"
                } else {
                    "VARCHAR(100)"
                }
                .into(),
                ..Field::default()
            })
            .collect();
        let at = grid(index, columns, (320.0, 280.0));
        let id = diagram.add(
            ElementKind::Table(Table {
                fields,
                ..Table::default()
            }),
            Rect::new(at.x, at.y, 200.0, 160.0),
            format!("table_{index:03}"),
        );
        edit::set_primary_key(&mut diagram, id, 0, true);
        ids.push(id);
    }
    let mut sequence = Sequence(7);
    let mut joined: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut attempts = 0;
    while joined.len() < relations {
        attempts += 1;
        if attempts > relations * 50 {
            return Err(format!("{tables} tables cannot hold {relations} relations"));
        }
        let (child, parent) = (sequence.below(tables), sequence.below(tables));
        if child == parent || joined.contains(&(child, parent)) {
            continue;
        }
        let (Some(child_id), Some(parent_id)) = (ids.get(child), ids.get(parent)) else {
            continue;
        };
        edit::connect_tables(&mut diagram, *child_id, *parent_id)?;
        joined.insert((child, parent));
    }
    Ok(diagram)
}

/// A flowchart of `nodes` steps, each joined to the next, with a branch every few steps.
pub fn flowchart(name: &str, nodes: usize) -> Result<Diagram, String> {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, name);
    let defs = [
        shape_def("flow_process")?,
        shape_def("flow_decision")?,
        shape_def("flow_document")?,
        shape_def("flow_terminator")?,
    ];
    let columns = columns_for(nodes) * 2;
    let mut ids: Vec<ElementId> = Vec::with_capacity(nodes);
    for index in 0..nodes {
        let Some(def) = defs.get(index % defs.len()) else {
            continue;
        };
        let id = edit::create_shape(&mut diagram, def, grid(index, columns, (220.0, 140.0)));
        if let Some(element) = diagram.get_mut(id) {
            element.text = format!("Step {index}");
        }
        ids.push(id);
    }
    link_chain(&mut diagram, &ids, 7)?;
    Ok(diagram)
}

/// A system design diagram of `nodes` services, each drawn with a bundled cloud icon.
pub fn architecture(name: &str, nodes: usize) -> Result<Diagram, String> {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, name);
    let def = shape_def(shapes::ICON_SHAPE)?;
    let columns = columns_for(nodes) * 2;
    let mut ids: Vec<ElementId> = Vec::with_capacity(nodes);
    for index in 0..nodes {
        let id = edit::create_shape(&mut diagram, def, grid(index, columns, (200.0, 150.0)));
        if let Some(element) = diagram.get_mut(id) {
            element.text = format!("Service {index}");
            if let Some(icon) = SERVICE_ICONS.get(index % SERVICE_ICONS.len()) {
                element.extra.insert(extra::ICON.into(), (*icon).into());
            }
        }
        ids.push(id);
    }
    link_chain(&mut diagram, &ids, 5)?;
    Ok(diagram)
}

/// Joins each shape to the next and every `skip`th one to the shape `skip` places later.
fn link_chain(diagram: &mut Diagram, ids: &[ElementId], skip: usize) -> Result<(), String> {
    for (index, pair) in ids.windows(2).enumerate() {
        if let [from, to] = pair {
            edit::connect_shapes(diagram, *from, *to)?;
        }
        if index % skip != 0 {
            continue;
        }
        if let (Some(from), Some(to)) = (ids.get(index), ids.get(index + skip)) {
            edit::connect_shapes(diagram, *from, *to)?;
        }
    }
    Ok(())
}

/// A whiteboard of `pictures` images, 256 by 192 pixels each, among `strokes` freehand pen strokes of 150 points.
pub fn board(name: &str, pictures: usize, strokes: usize) -> Result<Diagram, String> {
    let mut diagram = Diagram::new(DiagramKind::Excalidraw, name);
    let mut sequence = Sequence(7);
    let columns = columns_for(pictures);
    for index in 0..pictures {
        let png = picture_png(&mut sequence)?;
        let at = grid(index, columns, (220.0, 170.0));
        edit::create_picture(
            &mut diagram,
            Picture::from_bytes("image/png", &png),
            at,
            (160.0, 120.0),
        );
    }
    let span = (
        columns as f32 * 220.0,
        pictures.div_ceil(columns) as f32 * 170.0,
    );
    for _ in 0..strokes {
        let start = Point::new(
            sequence.below(span.0 as usize) as f32,
            sequence.below(span.1 as usize) as f32,
        );
        let turn = sequence.below(628) as f32 / 100.0;
        let pts: Vec<Point> = (0..150)
            .map(|i| {
                let t = i as f32 * 0.08;
                let wobble = (t * 3.0 + turn).sin() * 12.0;
                Point::new(
                    start.x + t * 40.0 * turn.cos() - wobble * turn.sin(),
                    start.y + t * 40.0 * turn.sin() + wobble * turn.cos(),
                )
            })
            .collect();
        let bounds = Rect::around(&pts).unwrap_or_default();
        let id = diagram.next_id();
        let line = Line {
            points: pts,
            smart: false,
            width: 1.5,
            ..Line::default()
        };
        let mut element = Element::new(id, ElementKind::Line(line), bounds, "");
        element.extra.insert(extra::FREEHAND.into(), "1".into());
        diagram.elements.push(element);
    }
    Ok(diagram)
}

/// A 256 by 192 PNG: a diagonal blend between two colors drawn from `sequence`, crossed by stripes.
fn picture_png(sequence: &mut Sequence) -> Result<Vec<u8>, String> {
    let mut color = || {
        [
            sequence.below(256) as f32,
            sequence.below(256) as f32,
            sequence.below(256) as f32,
        ]
    };
    let (from, to) = (color(), color());
    let image = image::RgbImage::from_fn(256, 192, |x, y| {
        let t = (x + y) as f32 / (256.0 + 192.0);
        let stripe = if (x / 16 + y / 16) % 2 == 0 {
            1.0
        } else {
            0.85
        };
        let mix = |channel: usize| ((from[channel] * (1.0 - t) + to[channel] * t) * stripe) as u8;
        image::Rgb([mix(0), mix(1), mix(2)])
    });
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png)
}

fn block(project_blocks: &mut Vec<Block>, kind: BlockKind) {
    let id = BlockId(project_blocks.len() as u32 + 1);
    project_blocks.push(Block::new(id, kind));
}

/// One logical model of 500 tables with ten columns each (some without a type, so the SQL panel lists problems) and
/// 1,000 layers, with 300 review comments on it, so every list of the side panels holds more rows than a window shows.
pub fn lists_project() -> Result<Project, String> {
    let mut diagram = logical_model("Lists 500", 500, 600)?;
    for layer in 0..1000 {
        diagram.add_layer(&format!("Layer {layer:04}"), "Base");
    }
    for (index, table) in diagram.elements.iter_mut().enumerate() {
        if let ElementKind::Table(table) = &mut table.kind {
            for column in 0..4 {
                table.fields.push(Field {
                    name: format!("extra_{column}"),
                    data_type: if column == 0 && index % 8 == 0 {
                        String::new()
                    } else {
                        "VARCHAR(100)".into()
                    },
                    ..Field::default()
                });
            }
        }
    }
    let mut project = Project::single(diagram);
    let model = project
        .models
        .first()
        .map(|m| m.id.clone())
        .ok_or("no model")?;
    for index in 0..300u32 {
        let id = project.next_comment_id();
        project.comments.push(cardinal_core::project::Comment {
            id,
            model: model.clone(),
            element: None,
            block: None,
            author: format!("Reviewer {}", index % 7),
            text: format!(
                "Comment {index}: this table needs a clearer name, a documented key and a decision on how it is archived."
            ),
            created: String::new(),
            resolved: false,
            reply_to: None,
            at: Some([100.0 + index as f32, 100.0]),
        });
    }
    Ok(project)
}

/// A project of ten diagrams, five documents with live blocks and a presentation of forty slides.
pub fn multi_project() -> Result<Project, String> {
    let mut project = Project::new("QA multi project");
    let mut models: Vec<ModelId> = Vec::new();
    let mut logical: Vec<ModelId> = Vec::new();
    for index in 0..10 {
        let name = format!("Diagram {}", index + 1);
        let diagram = match index % 3 {
            0 => logical_model(&name, 60, 80)?,
            1 => flowchart(&name, 90)?,
            _ => architecture(&name, 60)?,
        };
        let is_logical = diagram.kind == DiagramKind::Logical;
        let id = project.add_model(diagram);
        if is_logical {
            logical.push(id.clone());
        }
        models.push(id);
    }
    let first_logical = logical.first().cloned().ok_or("no logical model")?;
    for index in 0..5 {
        let id = project.add_paper(format!("Document {}", index + 1));
        let paper = project
            .paper_mut(&id)
            .ok_or_else(|| format!("the document {id} is missing"))?;
        let mut blocks = Vec::new();
        block(
            &mut blocks,
            BlockKind::heading(1, &format!("Chapter {}", index + 1)),
        );
        block(&mut blocks, BlockKind::Toc);
        for section in 0..12 {
            block(
                &mut blocks,
                BlockKind::heading(2, &format!("Section {}.{}", index + 1, section + 1)),
            );
            for line in 0..4 {
                block(
                    &mut blocks,
                    BlockKind::paragraph(&format!(
                        "Paragraph {line} of section {section}: the model keeps its tables, its keys and the decisions that shaped them, written once and read by everyone who builds on it."
                    )),
                );
            }
            let model = models
                .get(section % models.len())
                .cloned()
                .unwrap_or_default();
            block(
                &mut blocks,
                BlockKind::Diagram {
                    model,
                    width: 1.0,
                    crop: DiagramCrop::Whole,
                },
            );
        }
        block(
            &mut blocks,
            BlockKind::Dictionary {
                model: first_logical.clone(),
            },
        );
        block(
            &mut blocks,
            BlockKind::Ddl {
                model: first_logical.clone(),
                dialect: String::new(),
            },
        );
        block(
            &mut blocks,
            BlockKind::Check {
                model: first_logical.clone(),
            },
        );
        block(
            &mut blocks,
            BlockKind::Entities {
                model: first_logical.clone(),
            },
        );
        paper.blocks = blocks;
    }
    let mut deck = Presentation::new(project.next_model_id(), "QA presentation");
    for index in 0..40 {
        let layout = match index % 4 {
            0 => SlideLayout::Title,
            1 => SlideLayout::TitleText,
            2 => SlideLayout::DiagramTitle,
            _ => SlideLayout::TwoColumns,
        };
        let slide = slides::add_slide(&mut deck, usize::MAX, layout);
        slides::set_title_text(&mut deck, slide, &format!("Slide {}", index + 1));
        let model = models.get(index % models.len()).cloned();
        if layout != SlideLayout::Title && layout != SlideLayout::TitleText {
            slides::set_diagram(
                &mut deck,
                slide,
                model.map(|model| SlideDiagram {
                    model,
                    crop: DiagramCrop::Whole,
                }),
            );
        }
        if let Some(target) = deck.slide_mut(slide) {
            block(
                &mut target.body,
                BlockKind::paragraph("What this slide says, in one line."),
            );
        }
    }
    project.presentations.push(deck);
    Ok(project)
}

/// Writes every project of [`FILES`] into `dir`, creating it, and returns their paths.
pub fn write_all(dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let projects = [
        Project::single(logical_model("Logical 300", 300, 400)?),
        Project::single(flowchart("Flowchart 800", 800)?),
        // About 5,000 elements once the lines are counted.
        Project::single(flowchart("Flowchart 5000", 2334)?),
        Project::single(architecture("Architecture 300", 300)?),
        multi_project()?,
        lists_project()?,
        Project::single(board("Board", 150, 400)?),
    ];
    let mut written = Vec::new();
    for (name, project) in FILES.iter().zip(&projects) {
        let text = format::write(project).map_err(|error| error.to_string())?;
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(diagram: &Diagram, wanted: impl Fn(&ElementKind) -> bool) -> usize {
        diagram.elements.iter().filter(|e| wanted(&e.kind)).count()
    }

    #[test]
    fn the_logical_model_has_the_tables_and_foreign_keys_asked_for() {
        let diagram = logical_model("t", 40, 55).unwrap();
        assert_eq!(count(&diagram, |k| matches!(k, ElementKind::Table(_))), 40);
        let keys: usize = diagram
            .elements
            .iter()
            .filter_map(|e| e.table())
            .map(|table| {
                table
                    .constraints
                    .iter()
                    .filter(|c| c.kind == cardinal_core::ConstraintKind::ForeignKey)
                    .count()
            })
            .sum();
        assert_eq!(keys, 55);
    }

    #[test]
    fn more_relations_than_pairs_is_an_error() {
        assert!(logical_model("t", 3, 20).is_err());
    }

    #[test]
    fn the_flowchart_joins_its_steps() {
        let diagram = flowchart("t", 30).unwrap();
        assert_eq!(
            count(&diagram, |k| matches!(k, ElementKind::Shape { .. })),
            30
        );
        assert!(count(&diagram, |k| matches!(k, ElementKind::Line(_))) >= 29);
    }

    #[test]
    fn every_architecture_node_names_a_bundled_icon() {
        let diagram = architecture("t", 50).unwrap();
        let icons = diagram
            .elements
            .iter()
            .filter(|e| e.extra.contains_key(extra::ICON))
            .count();
        assert_eq!(icons, 50);
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal/assets/icons");
        for icon in SERVICE_ICONS {
            assert!(
                assets.join(format!("{icon}.svg")).exists(),
                "{icon} is not bundled"
            );
        }
    }

    #[test]
    fn the_lists_project_holds_five_hundred_tables_a_thousand_layers_and_the_comments() {
        let project = lists_project().unwrap();
        let diagram = &project.models.first().unwrap().diagram;
        assert_eq!(
            count(diagram, |kind| matches!(kind, ElementKind::Table(_))),
            500
        );
        assert_eq!(diagram.layers.len(), 1001);
        assert_eq!(project.comments.len(), 300);
    }

    #[test]
    fn the_multi_project_holds_ten_diagrams_five_documents_and_forty_slides() {
        let project = multi_project().unwrap();
        assert_eq!(project.models.len(), 10);
        assert_eq!(project.papers.len(), 5);
        assert_eq!(
            project.presentations.first().map(|p| p.slides.len()),
            Some(40)
        );
        let linked = project
            .papers
            .iter()
            .flat_map(|paper| &paper.blocks)
            .filter_map(|block| block.kind.linked_model())
            .all(|model| project.model(model).is_some());
        assert!(linked);
    }

    #[test]
    fn the_board_holds_its_pictures_and_freehand_strokes() {
        let board = board("Board", 6, 10).unwrap();
        assert_eq!(
            count(&board, |kind| matches!(kind, ElementKind::Shape { .. })),
            6
        );
        assert!(
            board
                .elements
                .iter()
                .filter(|e| e.picture.is_some())
                .count()
                == 6
        );
        let strokes: Vec<_> = board
            .elements
            .iter()
            .filter(|e| extra::freehand(&e.extra))
            .collect();
        assert_eq!(strokes.len(), 10);
        assert!(strokes
            .iter()
            .all(|e| e.line().is_some_and(|l| l.points.len() == 150)));
    }

    #[test]
    fn the_projects_are_written_and_read_back_the_same() {
        let dir = std::env::temp_dir().join("cardinal-perf-generate-test");
        std::fs::remove_dir_all(&dir).ok();
        let written = write_all(&dir).unwrap();
        assert_eq!(written.len(), FILES.len());
        let text = std::fs::read_to_string(dir.join("logical-300.cardinal")).unwrap();
        let project = format::read(&text).unwrap();
        let tables = project.models.first().map_or(0, |m| {
            count(&m.diagram, |k| matches!(k, ElementKind::Table(_)))
        });
        assert_eq!(tables, 300);
        let again = write_all(&dir).unwrap();
        assert_eq!(written, again);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
