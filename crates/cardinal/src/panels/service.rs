use cardinal_core::ElementId;
use cardinal_i18n::tr;
use gpui::Context;

use crate::panels::drawer::Drawer;
use crate::render::services::Icon;
use crate::workspace::Workspace;

pub(crate) use cardinal_editor::services::bindable_shape;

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
    pub fn bind_service(&mut self, id: ElementId, icon: Icon, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("side.edit.bind_service"), |diagram| {
            cardinal_editor::services::bind(diagram, id, &icon);
        });
        doc.select(vec![id]);
        self.inspector.invalidate();
        cx.notify();
    }

    /// Takes the service off the shape `id`, which goes back to its own drawing and, while unnamed, its default text.
    pub fn unbind_service(&mut self, id: ElementId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("side.edit.unbind_service"), |diagram| {
            cardinal_editor::services::unbind(diagram, id);
        });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Shows the service of the shape `id` as the shape that plays its part, when `card`, or as its bare icon,
    /// keeping its center, name and links.
    pub fn show_service_as(&mut self, id: ElementId, card: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(tr!("side.edit.service_look"), |diagram| {
            cardinal_editor::services::show_as(diagram, id, card);
        });
        self.inspector.invalidate();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use crate::render::services;
    use cardinal_editor::services::{service_shape, unnamed};
    use cardinal_core::{edit, shapes, Diagram, DiagramKind, Point};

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
