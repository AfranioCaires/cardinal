//! How long the engine takes on very large diagrams: routing, hit testing, saving, loading and arranging.
//!
//! The ceilings run with the other tests. The numbers come from the ignored report:
//! `cargo test --release -p cardinal-perf --test engine_timing -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::hint::black_box;
use std::time::Instant;

use cardinal_core::geom::Point;
use cardinal_core::layout::{self, HitIndex};
use cardinal_core::project::Project;
use cardinal_core::{format, route, Diagram};
use cardinal_layout::LayoutOptions;
use cardinal_perf::generate;

/// Milliseconds `run` takes, the best of `times` runs.
fn best<R>(times: usize, mut run: impl FnMut() -> R) -> f64 {
    (0..times)
        .map(|_| {
            let began = Instant::now();
            black_box(run());
            began.elapsed().as_secs_f64() * 1e3
        })
        .fold(f64::INFINITY, f64::min)
}

fn route_all(diagram: &Diagram) -> usize {
    route::with_routes(diagram, || {
        diagram
            .elements
            .iter()
            .filter(|element| element.line().is_some())
            .map(|element| layout::route(diagram, element).len())
            .sum()
    })
}

fn points(diagram: &Diagram, count: usize) -> Vec<Point> {
    let shapes: Vec<Point> = diagram
        .elements
        .iter()
        .filter(|element| element.line().is_none())
        .map(|element| element.bounds.center())
        .collect();
    let step = (shapes.len() / count).max(1);
    shapes.into_iter().step_by(step).take(count).collect()
}

/// Prints one timing per operation on `diagram`.
fn report(name: &str, diagram: Diagram) {
    let elements = diagram.elements.len();
    let row = |what: &str, ms: f64| {
        println!("{name:<16} {elements:>6} elements  {what:<22} {ms:>10.2} ms")
    };
    // The first routing of a logical model is the only one that runs the router: later ones are cached.
    row("route all, cold", best(1, || route_all(&diagram)));
    row("route all, warm", best(5, || route_all(&diagram)));
    row("extent", best(5, || layout::extent(&diagram)));
    row("hit index build", best(5, || HitIndex::build(&diagram)));
    let index = HitIndex::build(&diagram);
    let at = points(&diagram, 100);
    row(
        "100 hits, indexed",
        best(5, || {
            at.iter()
                .filter_map(|p| index.hit(&diagram, *p, 4.0))
                .count()
        }),
    );
    row(
        "20 hits, full scan",
        best(3, || {
            at.iter()
                .take(20)
                .filter_map(|p| layout::hit(&diagram, *p, 4.0))
                .count()
        }),
    );
    let project = Project::single(diagram.clone());
    row("save", best(3, || format::write(&project).unwrap()));
    let text = format::write(&project).unwrap();
    row("load", best(3, || format::read(&text).unwrap()));
    row(
        "arrange",
        best(1, || {
            let mut copy = diagram.clone();
            cardinal_layout::arrange(&mut copy, &LayoutOptions::default());
            copy
        }),
    );
}

/// Ceilings about ten times what a debug build takes, so only a change of complexity trips them on a slow runner.
/// Arranging is left to the report: unoptimized it takes over ten seconds per diagram.
#[test]
fn very_large_diagrams_stay_within_their_ceilings() {
    let diagrams = [
        generate::flowchart("Flowchart 5000", 2334).unwrap(),
        generate::logical_model("Logical 500", 500, 600).unwrap(),
    ];
    for diagram in diagrams {
        let name = diagram.name.clone();
        let within = |what: &str, ms: f64, ceiling: f64| {
            assert!(ms < ceiling, "{name}: {what} took {ms:.0} ms");
        };
        within("routing", best(1, || route_all(&diagram)), 15_000.0);
        within("routing again", best(1, || route_all(&diagram)), 1_000.0);
        within(
            "the hit index",
            best(1, || HitIndex::build(&diagram)),
            2_000.0,
        );
        let index = HitIndex::build(&diagram);
        let at = points(&diagram, 100);
        let hits = || {
            at.iter()
                .filter_map(|p| index.hit(&diagram, *p, 4.0))
                .count()
        };
        within("100 hits", best(1, hits), 500.0);
        let project = Project::single(diagram);
        within(
            "saving",
            best(1, || format::write(&project).unwrap()),
            3_000.0,
        );
        let text = format::write(&project).unwrap();
        within("loading", best(1, || format::read(&text).unwrap()), 3_000.0);
    }
}

#[test]
#[ignore = "a timing report, run in release"]
fn timing_report() {
    let began = Instant::now();
    let flowchart = generate::flowchart("Flowchart 5000", 2334).unwrap();
    println!(
        "generated flowchart in {:.0} ms",
        began.elapsed().as_secs_f64() * 1e3
    );
    let began = Instant::now();
    let logical = generate::logical_model("Logical 500", 500, 600).unwrap();
    println!(
        "generated logical model in {:.0} ms",
        began.elapsed().as_secs_f64() * 1e3
    );
    report("flowchart-5000", flowchart);
    report("logical-500", logical);
    let began = Instant::now();
    let project = generate::multi_project().unwrap();
    println!(
        "generated multi project in {:.0} ms",
        began.elapsed().as_secs_f64() * 1e3
    );
    println!(
        "multi project save {:.2} ms",
        best(3, || format::write(&project).unwrap())
    );
    let text = format::write(&project).unwrap();
    println!(
        "multi project load {:.2} ms",
        best(3, || format::read(&text).unwrap())
    );
}
