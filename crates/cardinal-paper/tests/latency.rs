#![allow(clippy::unwrap_used, clippy::expect_used)] // Helpers outside #[test] build fixtures and should fail loudly.

//! How long a keystroke takes to reach laid-out pages, on a real project. Run by hand, optimized:
//! `CARDINAL_QA_PROJECT=path/to/project.cardinal CARGO_PROFILE_TEST_OPT_LEVEL=3 cargo test -p cardinal-paper --test
//! latency -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use cardinal_core::paper::{edit, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_paper::{compile, to_typst, Aesthetic, Date, Labels, Markup, Session};

const TODAY: Date = Date {
    year: 2026,
    month: 12,
    day: 4,
};

const DIAGRAM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="120" viewBox="0 0 240 120">
<rect x="10" y="30" width="80" height="60" fill="#f4f4f4" stroke="#0a0a0a"/>
</svg>"##;

const KEYSTROKES: usize = 7;

fn svg(_: &ModelId, _: &DiagramCrop) -> Option<Vec<u8>> {
    Some(DIAGRAM.as_bytes().to_vec())
}

fn markup(paper: &Paper, project: &Project) -> Markup {
    let aesthetic = Aesthetic::builtin(&paper.props.aesthetic)
        .and_then(Result::ok)
        .unwrap_or_else(|| Aesthetic::builtin("especime").unwrap().unwrap());
    to_typst(paper, project, &aesthetic, &Labels::default(), &svg)
}

fn ms(duration: Duration) -> String {
    format!("{:.1} ms", duration.as_secs_f64() * 1000.0)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

fn measure(name: &str, project: &Project, mut paper: Paper) {
    let start = Instant::now();
    let first = markup(&paper, project);
    let markup_time = start.elapsed();
    let start = Instant::now();
    let pages = compile(&first, TODAY).unwrap();
    let cold = start.elapsed();
    let start = Instant::now();
    pages.text_map();
    let text_map = start.elapsed();
    let start = Instant::now();
    for i in 0..pages.len() {
        pages.svg(i);
    }
    let svgs = start.elapsed();
    let block = paper
        .blocks
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::Paragraph { .. }))
        .nth(paper.blocks.len() / 4)
        .or_else(|| paper.blocks.iter().find(|b| b.kind.is_text()))
        .map(|b| b.id)
        .unwrap();
    let mut session = Session::new(&first, TODAY).unwrap();
    session.compile(&first).unwrap();
    let (mut fresh, mut kept, mut typed) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..KEYSTROKES {
        edit::insert_text(&mut paper, block, 0, "a");
        let start = Instant::now();
        let edited = markup(&paper, project);
        typed.push(start.elapsed());
        let start = Instant::now();
        compile(&edited, TODAY).unwrap();
        fresh.push(start.elapsed());
        edit::insert_text(&mut paper, block, 0, "b");
        let edited = markup(&paper, project);
        let start = Instant::now();
        session.compile(&edited).unwrap();
        kept.push(start.elapsed());
    }
    println!(
        "{name}: {} pages; markup {}, cold compile {}, text map {}, SVG of every page {}; per keystroke (median of \
         {KEYSTROKES}): markup {}, compile {}, session compile {}",
        pages.len(),
        ms(markup_time),
        ms(cold),
        ms(text_map),
        ms(svgs),
        ms(median(typed)),
        ms(median(fresh)),
        ms(median(kept)),
    );
}

#[test]
#[ignore = "measures a QA project named by CARDINAL_QA_PROJECT"]
fn keystroke_to_layout_latency() {
    let Ok(path) = std::env::var("CARDINAL_QA_PROJECT") else {
        return;
    };
    let text = std::fs::read_to_string(path).unwrap();
    let project = cardinal_core::format::read(&text).unwrap();
    let mut sized: Vec<(usize, &Paper)> = project
        .papers
        .iter()
        .map(|paper| {
            (
                compile(&markup(paper, &project), TODAY).unwrap().len(),
                paper,
            )
        })
        .collect();
    sized.sort_by_key(|(pages, _)| *pages);
    let Some((_, largest)) = sized.last() else {
        return;
    };
    measure(&largest.name, &project, (*largest).clone());
    let mut short = Paper::new(ModelId("short".into()), "três páginas");
    for i in 0..30 {
        short.push(BlockKind::heading(2, &format!("Seção {i}")));
        short.push(BlockKind::paragraph(
            "Um parágrafo de texto corrido, com acentuação e frases longas o bastante para quebrar em duas linhas.",
        ));
    }
    measure("short", &project, short);
}
