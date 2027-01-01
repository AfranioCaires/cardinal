use std::path::PathBuf;
use std::sync::Arc;

use resvg::tiny_skia::Pixmap;
use resvg::usvg::fontdb::Database;

use crate::render::ToScene as _;
use crate::templates::Template;
use crate::theme::Tokens;

/// Pixels per diagram unit in the reference images.
const SCALE: f32 = 0.5;
/// How far apart, out of 255, two channels of a pixel may be before the pixel counts as changed.
const CHANNEL_SLACK: u8 = 24;
/// The share of changed pixels a picture may have and still match its reference.
const CHANGED_SHARE: f32 = 0.002;

fn bundled_fonts() -> Arc<Database> {
    let mut db = Database::new();
    for data in [
        super::HAND_FONT_DATA,
        super::SANS_FONT_DATA,
        super::CODE_FONT_DATA,
    ] {
        db.load_font_data(data.to_vec());
    }
    // The UI font differs per system; the generic family every exported text ends with stands in for it.
    db.set_sans_serif_family(cardinal_core::Font::SANS_FAMILY);
    db.set_monospace_family(cardinal_core::Font::CODE_FAMILY);
    Arc::new(db)
}

fn draw(diagram: &cardinal_core::Diagram, tokens: &Tokens, fonts: &Arc<Database>) -> Pixmap {
    let paper = cardinal_scene::svg::col(tokens.sheet.to_scene());
    let svg = super::export::svg_in(diagram, tokens, Some(&paper), "", "");
    let opt = resvg::usvg::Options {
        fontdb: fonts.clone(),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(&svg, &opt).expect("the scene is valid SVG");
    let size = tree.size();
    let mut pix = Pixmap::new(
        ((size.width() * SCALE).ceil() as u32).max(1),
        ((size.height() * SCALE).ceil() as u32).max(1),
    )
    .expect("the picture fits in memory");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(SCALE, SCALE),
        &mut pix.as_mut(),
    );
    pix
}

/// The share of pixels of `before` and `after` that differ, or `None` when their sizes do.
fn changed(before: &Pixmap, after: &Pixmap) -> Option<f32> {
    if (before.width(), before.height()) != (after.width(), after.height()) {
        return None;
    }
    let off = before
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.data().as_chunks::<4>().0)
        .filter(|(p, q)| {
            p.iter()
                .zip(q.iter())
                .any(|(x, y)| x.abs_diff(*y) > CHANNEL_SLACK)
        })
        .count();
    Some(off as f32 / (before.width() * before.height()).max(1) as f32)
}

#[test]
fn templates_look_as_they_did() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    std::fs::create_dir_all(&dir).expect("the golden folder can be made");
    let update = std::env::var_os("CARDINAL_UPDATE_GOLDEN").is_some();
    let _language = crate::shell::modal::tests::LANGUAGE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cardinal_i18n::set_language("en");
    let fonts = bundled_fonts();
    let mut failures = Vec::new();
    for template in Template::ALL {
        let diagram = template.build();
        for (theme, tokens) in [("light", Tokens::light()), ("dark", Tokens::dark())] {
            let name = format!("{template:?}-{theme}").to_lowercase();
            let path = dir.join(format!("{name}.png"));
            let now = draw(&diagram, &tokens, &fonts);
            let before = (!update).then(|| Pixmap::load_png(&path).ok()).flatten();
            let Some(before) = before else {
                now.save_png(&path).expect("the reference can be written");
                continue;
            };
            let share = changed(&before, &now);
            if share.is_none_or(|s| s > CHANGED_SHARE) {
                now.save_png(dir.join(format!("{name}.actual.png")))
                    .expect("the changed picture can be written");
                failures.push(format!("{name}: {share:?} of the pixels changed"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "pictures changed:\n{}",
        failures.join("\n")
    );
}
