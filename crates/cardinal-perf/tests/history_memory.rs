//! How much memory the undo history of a large diagram takes, and how long recording a step takes.
//!
//! A counting allocator wraps the system one, so the heap growth of a run of edits is exact. Run with `--release
//! -- --nocapture` for the latency numbers; in a debug build they only show the shape.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Instant;

use cardinal_core::history::History;
use cardinal_core::layout::move_elements;
use cardinal_core::{Diagram, ElementId};
use cardinal_perf::generate;

struct Counting;

static LIVE: AtomicIsize = AtomicIsize::new(0);

// SAFETY: every call is forwarded to `System` with the same arguments; the counter only adds bookkeeping.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: forwarded unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        // SAFETY: forwarded unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_add(
            new_size as isize - layout.size() as isize,
            Ordering::Relaxed,
        );
        // SAFETY: forwarded unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn live() -> isize {
    LIVE.load(Ordering::Relaxed)
}

fn mb(bytes: isize) -> f64 {
    bytes as f64 / 1_048_576.0
}

/// The heap one copy of `diagram` takes, in bytes.
fn size_of_copy(diagram: &Diagram) -> isize {
    let before = live();
    let copy = diagram.clone();
    let size = live() - before;
    drop(copy);
    size
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted.get(i).copied().unwrap_or(0.0)
}

/// What `steps` edits did to the heap, and how long recording and undoing each one took.
struct Outcome {
    history_bytes: isize,
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
    /// The p50 of copying the whole diagram at the same steps, what recording cost when every step was a copy.
    copy_p50_us: f64,
    undo_p50_us: f64,
    undo_p95_us: f64,
}

/// Runs `steps` edits on `diagram`, recording each one first like `Document::edit` does, then undoes them all.
fn run(diagram: &mut Diagram, steps: usize, edit: impl Fn(&mut Diagram, usize)) -> Outcome {
    let mut history: History = History::new(200);
    let start = live();
    let mut spent = Vec::with_capacity(steps);
    let mut copying = Vec::with_capacity(steps);
    for step in 0..steps {
        let began = Instant::now();
        let copy = diagram.clone();
        copying.push(began.elapsed().as_secs_f64() * 1e6);
        drop(copy);
        let began = Instant::now();
        history.record("edit", diagram);
        spent.push(began.elapsed().as_secs_f64() * 1e6);
        edit(diagram, step);
    }
    let history_bytes = live() - start;
    let mut undoing = Vec::with_capacity(steps);
    loop {
        let began = Instant::now();
        if history.undo(diagram).is_none() {
            break;
        }
        undoing.push(began.elapsed().as_secs_f64() * 1e6);
    }
    spent.sort_by(f64::total_cmp);
    copying.sort_by(f64::total_cmp);
    undoing.sort_by(f64::total_cmp);
    drop(history);
    Outcome {
        history_bytes,
        p50_us: percentile(&spent, 0.5),
        p95_us: percentile(&spent, 0.95),
        p99_us: percentile(&spent, 0.99),
        copy_p50_us: percentile(&copying, 0.5),
        undo_p50_us: percentile(&undoing, 0.5),
        undo_p95_us: percentile(&undoing, 0.95),
    }
}

fn nodes(diagram: &Diagram) -> Vec<ElementId> {
    diagram
        .elements
        .iter()
        .filter(|e| e.line().is_none())
        .map(|e| e.id)
        .collect()
}

fn report(name: &str, diagram: &Diagram, scenario: &str, outcome: &Outcome) {
    println!(
        "{name:<14} {scenario:<26} copy {:>6.2} MB  history {:>8.2} MB  record p50 {:>8.1} us  p95 {:>8.1} us  p99 {:>8.1} us  whole copy p50 {:>8.1} us  undo p50 {:>8.1} us  p95 {:>8.1} us",
        mb(size_of_copy(diagram)),
        mb(outcome.history_bytes),
        outcome.p50_us,
        outcome.p95_us,
        outcome.p99_us,
        outcome.copy_p50_us,
        outcome.undo_p50_us,
        outcome.undo_p95_us,
    );
}

fn models() -> Vec<(&'static str, Diagram)> {
    vec![
        (
            "flowchart-800",
            generate::flowchart("Flowchart 800", 800).unwrap(),
        ),
        (
            "logical-300",
            generate::logical_model("Logical 300", 300, 400).unwrap(),
        ),
        ("board", generate::board("Board", 150, 400).unwrap()),
    ]
}

/// 200 single-element moves, 10 moves of everything (the drag-many run of 30 s) and 200 steps of typing into one
/// element. Steps share what they did not change, so the single moves stay far below 200 copies.
#[test]
fn history_memory_and_record_latency() {
    for (name, model) in models() {
        let mut diagram = model.clone();
        let ids = nodes(&diagram);
        let single = run(&mut diagram, 200, |d, step| {
            let id = ids[step % ids.len()];
            move_elements(d, &[id], 10.0, 0.0);
        });
        report(name, &diagram, "200 single moves", &single);
        assert!(
            single.history_bytes < 10 * size_of_copy(&diagram),
            "200 steps that each moved one element of {name} should share the rest"
        );

        let mut diagram = model.clone();
        let all: Vec<ElementId> = diagram.elements.iter().map(|e| e.id).collect();
        let many = run(&mut diagram, 10, |d, _| move_elements(d, &all, 5.0, 5.0));
        report(name, &diagram, "10 moves of everything", &many);

        let mut diagram = model;
        let typed = ids[0];
        let typing = run(&mut diagram, 200, |d, _| {
            if let Some(element) = d.get_mut(typed) {
                element.text.push('a');
            }
        });
        report(name, &diagram, "200 typing steps", &typing);
    }
}
