//! Workspace actions triggered from the SQL panel.
//!
//! Fixing a field type from a problem, revealing a field on the canvas, changing the target dialect and the
//! project settings that shape the DDL, marking the current schema as a migration baseline, and saving the
//! generated script to disk. Each action edits the document through the workspace so that undo and dirty
//! tracking keep working.

use super::*;

impl Workspace {
    pub(super) fn fix_field_type(
        &mut self,
        table: cardinal_core::ElementId,
        field: &str,
        ty: &str,
        cx: &mut Context<Self>,
    ) {
        let (field, ty) = (field.to_string(), ty.to_string());
        self.edit_doc(tr!("sql_panel.edit_set_type"), cx, move |diagram| {
            if let Some(tb) = diagram.get_mut(table).and_then(|e| match &mut e.kind {
                cardinal_core::ElementKind::Table(tb) => Some(tb),
                _ => None,
            }) {
                if let Some(column) = tb.fields.iter_mut().find(|f| f.name == field) {
                    column.data_type = ty;
                }
            }
        });
    }

    pub(super) fn show_field(
        &mut self,
        table: cardinal_core::ElementId,
        field: &str,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let index = doc.diagram.get(table).and_then(|e| match &e.kind {
            cardinal_core::ElementKind::Table(tb) => tb.fields.iter().position(|f| f.name == field),
            _ => None,
        });
        doc.select(vec![table]);
        doc.field = index.map(|i| (table, i));
        self.inspector.invalidate();
        self.reveal_properties(cx);
        self.inspector.focus_name_next(window, cx);
    }

    pub fn select_only(&mut self, id: cardinal_core::ElementId, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.select(vec![id]);
        }
        self.inspector.invalidate();
        cx.notify();
    }

    pub(super) fn set_project_setting(&mut self, key: &str, value: &str, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.edit_project(|project| {
                project.settings.insert(key.into(), value.into());
            });
        }
        cx.notify();
    }

    pub(super) fn set_target(&mut self, target: Target, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            doc.edit_project(|project| {
                project
                    .settings
                    .insert(DIALECT_KEY.into(), target.name().into());
            });
        }
        cx.notify();
    }

    pub(super) fn mark_version(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let diagram = doc.diagram.clone();
        let model = doc.active_model.clone();
        let mut label = String::new();
        doc.edit_project(|project| {
            let id = project.next_snapshot_id();
            label = tr!("sql_panel.version_label", id = id);
            project.snapshots.push(Snapshot {
                id,
                model,
                label: label.clone(),
                created: String::new(),
                diagram,
            });
        });
        self.sql_migration = true;
        self.say(
            crate::workspace::said!(tr!("sql_panel.version_marked", label = label)),
            Tone::Ok,
        );
        cx.notify();
    }

    pub(super) fn save_sql(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let text = script(doc, self.sql_migration).text;
        let ext = target_of(doc).ext();
        let sug = crate::io::suggested_path(doc).with_extension(ext);
        self.ask_save_path(
            tr!("sql_panel.save"),
            &ext.to_uppercase(),
            &[ext],
            sug,
            cx,
            move |this, path, cx| {
                match crate::io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!("sql_panel.saved_to", path = path.display())),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!("sql_panel.save_failed", error = error)),
                        Some(path.clone()),
                    ),
                }
                cx.notify();
            },
        );
    }
}
