//! The service icons a diagram can add or bind: the catalog the icons drawer searches, and the shapes that can stand
//! for a service.

use cardinal_core::{
    edit, extra, shapes, Diagram, DiagramKind, Element, ElementId, ElementKind, IconQuery, LayerId,
    Point, Rect,
};
use cardinal_scene::services::{self, Icon, ServiceIcon, ICONS};

use crate::kinds::{self, Services};

/// The sets the filter offers after "all", as they are named in the manifest.
pub const SETS: [&str; 6] = ["general", "aws", "azure", "gcp", "k8s", "brands"];

/// How many bundled icons answer `query`, per set of [`SETS`].
pub fn set_counts(query: &IconQuery) -> [usize; SETS.len()] {
    let mut counts = [0; SETS.len()];
    for icon in ICONS
        .iter()
        .filter(|i| query.matches(i.label, i.category, i.id))
    {
        if let Some(i) = SETS.iter().position(|set| *set == icon.set) {
            if let Some(count) = counts.get_mut(i) {
                *count += 1;
            }
        }
    }
    counts
}

/// The bundled icons that answer `query` in `set` (an index of [`SETS`] plus one; 0 for every set), in manifest order.
pub fn found(query: &IconQuery, set: usize) -> Vec<&'static ServiceIcon> {
    let set = set.checked_sub(1).and_then(|i| SETS.get(i));
    ICONS
        .iter()
        .filter(|i| set.is_none_or(|s| i.set == *s))
        .filter(|i| query.matches(i.label, i.category, i.id))
        .collect()
}

/// The open project's own icons whose name answers `query`, in the order they were added.
pub fn found_in_project(query: &IconQuery) -> Vec<Icon> {
    services::project_icons()
        .into_iter()
        .filter(|icon| query.matches(icon.label(), "", icon.id()))
        .collect()
}

/// Whether `text` is what a shape says before anyone names it: nothing, its default text or the product name of the
/// service it was bound to.
pub fn unnamed(element: &Element, shape: &str) -> bool {
    let default = shapes::def(shape).map_or("", |d| d.text());
    let product = services::bound(element);
    element.text.is_empty()
        || element.text == default
        || product.is_some_and(|icon| element.text == icon.label())
}

/// The id of the shape `element` is, when it can stand for a service.
pub fn service_shape(element: &Element) -> Option<&str> {
    match &element.kind {
        ElementKind::Shape { shape }
            if shapes::takes_service(shape) && element.picture.is_none() =>
        {
            Some(shape)
        }
        _ => None,
    }
}

/// The service shape of `element` when a diagram of kind `kind` lets it pick a service: system design diagrams let any
/// service shape, the others only one already bound to a service.
pub fn bindable_shape(element: &Element, kind: DiagramKind) -> Option<&str> {
    service_shape(element).filter(|_| {
        kinds::ui(kind).services == Services::Shapes || services::bound(element).is_some()
    })
}

/// Binds the shape `id` of `diagram` to `icon`: it shows the service and, while unnamed, takes its product name.
pub fn bind(diagram: &mut Diagram, id: ElementId, icon: &Icon) {
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let Some(shape) = service_shape(element).map(str::to_string) else {
        return;
    };
    if unnamed(element, &shape) {
        element.text = icon.label().to_string();
    }
    element.extra.insert(extra::ICON.into(), icon.id().into());
}

/// Takes the service off shape `id`, which goes back to its own drawing and, while unnamed, its default text.
pub fn unbind(diagram: &mut Diagram, id: ElementId) {
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let Some(shape) = service_shape(element).map(str::to_string) else {
        return;
    };
    if unnamed(element, &shape) {
        element.text = shapes::def(&shape).map_or("", |def| def.text()).to_string();
    }
    element.extra.remove(extra::ICON);
}

/// Shows the service of shape `id` as the shape that plays its part, when `card`, or as its bare icon, keeping its
/// centre, name and links.
pub fn show_as(diagram: &mut Diagram, id: ElementId, card: bool) {
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let Some(icon) = services::bound(element) else {
        return;
    };
    let to = icon.shape(card);
    let Some(def) = shapes::def(to) else { return };
    let point = element.bounds.center();
    let (w, h) = def.size;
    element.kind = ElementKind::Shape {
        shape: to.to_string(),
    };
    element.bounds = Rect::new(
        (point.x - w / 2.0).round(),
        (point.y - h / 2.0).round(),
        w,
        h,
    );
}

/// Adds `icon` to `diagram` centred on `at`, on layer `layer`, labelled with its product name, inside the container
/// that lies there. In system design the service comes as the shape that plays its part, bound to it; elsewhere as
/// its bare icon.
pub fn place(
    diagram: &mut Diagram,
    icon: &Icon,
    at: Point,
    layer: Option<LayerId>,
) -> Option<ElementId> {
    let system = kinds::ui(diagram.kind).services == Services::Shapes;
    let def = shapes::def(icon.shape(system))?;
    let id = edit::create_shape(diagram, def, at);
    let element = diagram.get_mut(id)?;
    element.text = icon.label().to_string();
    element.extra.insert(extra::ICON.into(), icon.id().into());
    element.layer = layer;
    diagram.adopt(&[id]);
    Some(id)
}

#[cfg(test)]
mod tests;
