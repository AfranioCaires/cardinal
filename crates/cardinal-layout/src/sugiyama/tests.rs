//! Tests for the layered layout engine.

use super::*;

fn params() -> Params {
    Params {
        h_gap: 20.0,
        v_gap: 30.0,
        comp_gap: 40.0,
        align_top: true,
        horizontal: false,
    }
}

#[test]
fn parents_above_children_and_no_overlap() {
    let sizes = vec![(100.0, 50.0); 5];
    let edges = vec![(0, 1), (0, 2), (1, 3), (2, 3), (0, 4)];
    let pts = layout(&sizes, &edges, &params());
    for &(parent, child) in &edges {
        assert!(pts[parent].y + 50.0 <= pts[child].y, "{pts:?}");
    }
    for i in 0..5 {
        for j in i + 1..5 {
            let (first, second) = (pts[i], pts[j]);
            let overlap = first.x < second.x + 100.0
                && second.x < first.x + 100.0
                && first.y < second.y + 50.0
                && second.y < first.y + 50.0;
            assert!(!overlap, "{i} {j} {pts:?}");
        }
    }
}

#[test]
fn cycles_and_components_are_handled() {
    let sizes = vec![(50.0, 20.0); 6];
    let edges = vec![(0, 1), (1, 2), (2, 0), (3, 3), (4, 5)];
    let pts = layout(&sizes, &edges, &params());
    assert_eq!(pts.len(), 6);
    assert_eq!(pts, layout(&sizes, &edges, &params()), "deterministic");
}

#[test]
fn crossing_reduction_untangles_a_twist() {
    let sizes = vec![(40.0, 20.0); 4];
    let pts = layout(&sizes, &[(0, 3), (1, 2), (0, 2)], &params());
    assert_eq!(pts[0].x < pts[1].x, pts[3].x < pts[2].x, "{pts:?}");
}

#[test]
fn isotonic_respects_order() {
    let y = isotonic(&[3.0, 1.0, 2.0], &[1.0, 1.0, 1.0]);
    assert!(y.windows(2).all(|w| w[0] <= w[1] + 1e-6), "{y:?}");
}
