use cardinal_core::{edit, shapes, Diagram, DiagramKind, IconQuery, Point};
use cardinal_scene::services::{self, ICONS};

use super::*;

#[test]
fn searching_fila_finds_sqs() {
    let hits = found(&IconQuery::new("fila"), 0);
    assert!(hits.iter().any(|icon| icon.id == "aws/sqs"));
    assert!(hits.iter().any(|icon| icon.id == "gcp/pubsub"));
}

#[test]
fn every_set_of_the_manifest_has_a_chip_and_the_counts_add_up() {
    let counts = set_counts(&IconQuery::default());
    assert_eq!(counts.iter().sum::<usize>(), ICONS.len());
    assert!(counts.iter().all(|count| *count > 0));
}

#[test]
fn counts_follow_the_search() {
    let counts = set_counts(&IconQuery::new("fila"));
    let aws = SETS.iter().position(|set| *set == "aws").unwrap();
    assert!(counts[aws] >= 1);
    assert!(counts.iter().sum::<usize>() < ICONS.len());
}

#[test]
fn a_set_filter_keeps_only_that_set() {
    let gcp = SETS.iter().position(|set| *set == "gcp").unwrap() + 1;
    let hits = found(&IconQuery::default(), gcp);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|icon| icon.set == "gcp"));
}

#[test]
fn a_service_placed_in_system_design_is_the_shape_that_plays_its_part() {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "d");
    let s3: Icon = services::find("aws/s3").unwrap().into();
    let id = place(&mut diagram, &s3, Point::new(0.0, 0.0), None).unwrap();
    let element = diagram.get(id).unwrap();
    assert_eq!(service_shape(element), Some("sys_bucket"));
    assert_eq!(element.text, "Amazon S3");
}

#[test]
fn binding_names_an_unnamed_shape_and_keeps_a_named_one() {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "d");
    let bucket = shapes::def("sys_bucket").unwrap();
    let plain = edit::create_shape(&mut diagram, bucket, Point::new(0.0, 0.0));
    let named = edit::create_shape(&mut diagram, bucket, Point::new(200.0, 0.0));
    diagram.get_mut(named).unwrap().text = "Fotos".into();
    let s3: Icon = services::find("aws/s3").unwrap().into();
    bind(&mut diagram, plain, &s3);
    bind(&mut diagram, named, &s3);
    assert_eq!(diagram.get(plain).unwrap().text, "Amazon S3");
    assert_eq!(diagram.get(named).unwrap().text, "Fotos");
    assert!(bindable_shape(diagram.get(named).unwrap(), DiagramKind::SystemDesign).is_some());
}

#[test]
fn unbinding_gives_an_unnamed_shape_back_its_own_text() {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "d");
    let bucket = shapes::def("sys_bucket").unwrap();
    let id = edit::create_shape(&mut diagram, bucket, Point::new(0.0, 0.0));
    let s3: Icon = services::find("aws/s3").unwrap().into();
    bind(&mut diagram, id, &s3);
    unbind(&mut diagram, id);
    let element = diagram.get(id).unwrap();
    assert_eq!(element.text, bucket.text());
    assert!(services::bound(element).is_none());
}

#[test]
fn a_service_shows_as_its_bare_icon_and_back_keeping_its_centre() {
    let mut diagram = Diagram::new(DiagramKind::SystemDesign, "d");
    let s3: Icon = services::find("aws/s3").unwrap().into();
    let id = place(&mut diagram, &s3, Point::new(100.0, 100.0), None).unwrap();
    let centre = diagram.get(id).unwrap().bounds.center();
    show_as(&mut diagram, id, false);
    let bare = diagram.get(id).unwrap();
    assert_eq!(
        bindable_shape(bare, DiagramKind::SystemDesign),
        Some(shapes::ICON_SHAPE)
    );
    assert!((bare.bounds.center().x - centre.x).abs() <= 0.5);
    show_as(&mut diagram, id, true);
    let card = diagram.get(id).unwrap();
    assert_eq!(
        bindable_shape(card, DiagramKind::SystemDesign),
        Some("sys_bucket")
    );
}
