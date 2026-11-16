use cardinal_core::{extra, shapes, DiagramKind, Element, ElementId, ElementKind, Rect};
use cardinal_i18n::tr;
use gpui::Context;

use crate::panels::drawer::Drawer;
use crate::render::services::{self, ServiceIcon};
use crate::workspace::Workspace;

/// Whether `text` is what a shape says before anyone names it: nothing, its default text or the product name of the
/// service it was bound to.
fn unnamed(element: &Element, shape: &str) -> bool {
    let default = shapes::def(shape).map_or("", |d| d.text());
    let product = services::bound(element).map_or("", |i| i.label);
    element.text.is_empty() || element.text == default || element.text == product
}

/// The id of the shape `element` is, when it can stand for a service.
pub(crate) fn service_shape(element: &Element) -> Option<&str> {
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
pub(crate) fn bindable_shape(element: &Element, kind: DiagramKind) -> Option<&str> {
    service_shape(element).filter(|_| {
        crate::kinds::ui(kind).services == crate::kinds::Services::Shapes
            || services::bound(element).is_some()
    })
}

impl Workspace {
    /// Opens the icons panel to choose the service the shape `id` stands for; the next icon clicked binds it.
    pub fn pick_service(&mut self, id: ElementId, cx: &mut Context<Self>) {
        self.panes.icon_target = Some(id);
        if self.shown_drawer() != Some(Drawer::Icons) {
            self.toggle_drawer(Drawer::Icons, cx);
        }
        cx.notify();
    }

    /// Stops choosing a service in the icons panel.
    pub fn cancel_pick_service(&mut self, cx: &mut Context<Self>) {
        self.panes.icon_target = None;
        cx.notify();
    }

    /// Binds the shape `id` to `icon`: it shows the service and, while unnamed, takes its product name.
    pub fn bind_service(
        &mut self,
        id: ElementId,
        icon: &'static ServiceIcon,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("side.edit.bind_service"), |diagram| {
            let Some(element) = diagram.get_mut(id) else {
                return;
            };
            let Some(shape) = service_shape(element).map(str::to_string) else {
                return;
            };
            if unnamed(element, &shape) {
                element.text = icon.label.to_string();
            }
            element.extra.insert(extra::ICON.into(), icon.id.into());
        });
        doc.select(vec![id]);
        self.inspector.invalidate();
        cx.notify();
    }

    /// Takes the service off the shape `id`, which goes back to its own drawing and, while unnamed, its default text.
    pub fn unbind_service(&mut self, id: ElementId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("side.edit.unbind_service"), |diagram| {
            let Some(element) = diagram.get_mut(id) else {
                return;
            };
            let Some(shape) = service_shape(element).map(str::to_string) else {
                return;
            };
            if unnamed(element, &shape) {
                element.text = shapes::def(&shape)
                    .map_or("", |diagram| diagram.text())
                    .to_string();
            }
            element.extra.remove(extra::ICON);
        });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Shows the service of the shape `id` as the shape that plays its part, when `card`, or as its bare icon,
    /// keeping its center, name and links.
    pub fn show_service_as(&mut self, id: ElementId, card: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("side.edit.service_look"), |diagram| {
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
        });
        self.inspector.invalidate();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, Diagram, DiagramKind, Point};

    #[test]
    fn services_play_the_part_of_their_shape() {
        let s3 = services::find("aws/s3").unwrap();
        assert_eq!(s3.role(), "sys_bucket");
        assert_eq!(
            services::find("aws/rds").map(|i| i.role()),
            Some("sys_database")
        );
        let mut diagram = Diagram::new(DiagramKind::SystemDesign, "d");
        let id = edit::create_shape(
            &mut diagram,
            shapes::def("sys_bucket").unwrap(),
            Point::new(0.0, 0.0),
        );
        let element = diagram.get(id).unwrap();
        assert!(unnamed(element, "sys_bucket"));
        assert_eq!(service_shape(element), Some("sys_bucket"));
        let zone = edit::create_shape(
            &mut diagram,
            shapes::def("sys_zone").unwrap(),
            Point::new(0.0, 0.0),
        );
        assert_eq!(service_shape(diagram.get(zone).unwrap()), None);
    }
}
