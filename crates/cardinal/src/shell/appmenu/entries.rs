//! Row lists for the three menus, filtered by what the active document can do.
use super::*;
use cardinal_i18n::tr;
use std::path::PathBuf;

use crate::commands::Cmd;
use crate::tools::Tool;
use crate::workspace::Workspace;

impl Workspace {
    /// The workspaces, then the actions that add one, as the editor board draws the menu. The web build has the one
    /// virtual workspace and no folders to add.
    pub(super) fn space_entries(&self) -> Vec<Entry> {
        let current = self.space_index();
        let mut entries: Vec<Entry> = self
            .space_labels()
            .iter()
            .enumerate()
            .map(|(i, label)| Entry::choice(label, Cmd::Space(i), current == Some(i)))
            .collect();
        if cfg!(not(target_family = "wasm")) {
            entries.push(Entry::Rule);
            entries.push(Entry::item(tr!("menu.space_new"), Cmd::NewSpace));
            entries.push(Entry::item(tr!("menu.space_open"), Cmd::OpenSpaceFolder));
        }
        entries
    }

    /// The actions on the current workspace, opened by right-clicking its row. Searching it also has Ctrl+Shift+F.
    pub(super) fn space_actions_entries(&self) -> Vec<Entry> {
        let mut entries = vec![Entry::item(tr!("menu.space_rename"), Cmd::RenameSpace)];
        if cfg!(not(target_family = "wasm")) {
            entries.push(Entry::item(tr!("menu.space_remove"), Cmd::RemoveSpace));
            entries.push(Entry::Rule);
            entries.push(Entry::item(tr!("menu.space_search"), Cmd::SearchSpace));
        }
        entries
    }

    /// The diagrams and documents of the active project, then the views of the shown diagram.
    pub(super) fn items_entries(&self) -> Vec<Entry> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let shown = doc.open_item().clone();
        let mut entries = vec![Entry::Heading(tr!("shell.items.diagrams"))];
        for (id, _, name) in doc.models() {
            let on = id == shown;
            entries.push(Entry::choice(&name, Cmd::SwitchModel(id), on));
        }
        entries.push(Entry::SubKinds {
            label: tr!("shell.items.new_diagram"),
            first: Vec::new(),
            make: Cmd::AddModel,
        });
        entries.push(Entry::Rule);
        entries.push(Entry::Heading(tr!("shell.items.documents")));
        for (id, name) in doc.papers() {
            let on = id == shown;
            entries.push(Entry::choice(&name, Cmd::SwitchModel(id), on));
        }
        entries.push(Entry::item(tr!("shell.items.new_document"), Cmd::AddPaper));
        entries.push(Entry::Rule);
        entries.push(Entry::Heading(tr!("shell.items.presentations")));
        for (id, name) in doc.presentations() {
            let on = id == shown;
            entries.push(Entry::choice(&name, Cmd::SwitchModel(id), on));
        }
        entries.push(Entry::item(
            tr!("shell.items.new_presentation"),
            Cmd::AddPresentation,
        ));
        if doc.open_item() == &doc.active_model {
            let active = doc.view.clone();
            entries.push(Entry::Rule);
            entries.push(Entry::Heading(tr!("shell.items.views")));
            let views = self.views();
            if !views.is_empty() {
                entries.push(Entry::choice(
                    tr!("shell.all"),
                    Cmd::View(None),
                    active.is_none(),
                ));
            }
            for view in views {
                let on = active.as_deref() == Some(view.id.as_str());
                entries.push(Entry::choice(&view.name, Cmd::View(Some(view.id)), on));
            }
            entries.push(Entry::item(tr!("palette.new_view"), Cmd::NewView));
            if active.is_some() {
                entries.push(Entry::item(tr!("palette.remove_view"), Cmd::RemoveView));
            }
        }
        entries
    }

    /// Closing the tab the menu was opened on, the others, those to its right, or all.
    pub(super) fn tab_actions_entries(&self) -> Vec<Entry> {
        let Some(at) = self.active else {
            return Vec::new();
        };
        let mut entries = vec![Entry::item(tr!("shell.project.close"), Cmd::Close)];
        if self.docs.len() > 1 {
            entries.push(Entry::item(
                tr!("shell.project.close_others"),
                Cmd::CloseOthers,
            ));
        }
        if at + 1 < self.docs.len() {
            entries.push(Entry::item(
                tr!("shell.project.close_right"),
                Cmd::CloseRight,
            ));
        }
        entries.push(Entry::item(tr!("shell.project.close_all"), Cmd::CloseAll));
        entries
    }

    /// Rename, duplicate and remove of the item the menu was opened on.
    pub(super) fn item_actions_entries(&self) -> Vec<Entry> {
        let Some(id) = self.item_menu_target.clone() else {
            return Vec::new();
        };
        vec![
            Entry::item(tr!("shell.project.rename"), Cmd::RenameItem(id.clone())),
            Entry::item(
                tr!("shell.project.duplicate"),
                Cmd::DuplicateItem(id.clone()),
            ),
            Entry::Rule,
            Entry::item(tr!("shell.remove"), Cmd::RemoveItem(id)),
        ]
    }

    /// Every kind of diagram, then a document, to add to the active project.
    pub(super) fn new_item_entries(&self) -> Vec<Entry> {
        let mut entries = vec![Entry::Kinds {
            make: Cmd::AddModel,
        }];
        entries.push(Entry::Rule);
        entries.push(Entry::item(tr!("shell.items.new_document"), Cmd::AddPaper));
        entries.push(Entry::item(
            tr!("shell.items.new_presentation"),
            Cmd::AddPresentation,
        ));
        entries
    }

    /// What can be done to the slide shown from its thumbnail.
    pub(super) fn slide_action_entries(&self) -> Vec<Entry> {
        vec![
            Entry::item(tr!("slides.duplicate"), Cmd::DuplicateSlide),
            Entry::Rule,
            Entry::item(tr!("slides.remove"), Cmd::RemoveSlide),
        ]
    }

    /// Showing the open presentation.
    pub(super) fn present_entries(&self) -> Vec<Entry> {
        vec![
            Entry::item(tr!("slides.present.start"), Cmd::Present(true)),
            Entry::item(tr!("slides.present.here"), Cmd::Present(false)),
            Entry::item(tr!("slides.present.presenter"), Cmd::PresentWithNotes),
        ]
    }

    pub(super) fn insert_entries(&self) -> Vec<Entry> {
        let (x, y) = self.menu_at;
        self.insert_kinds()
            .into_iter()
            .map(|entry| Entry::item(entry.label(), Cmd::Insert(entry, x, y)))
            .collect()
    }

    pub(super) fn menu_entries(&self, which: Which) -> Vec<Entry> {
        match which {
            Which::Canvas => return self.canvas_entries(),
            Which::Recent => return self.recent_entries(),
            Which::Space => return self.space_entries(),
            Which::SpaceActions => return self.space_actions_entries(),
            Which::Items => return self.items_entries(),
            Which::TabActions => return self.tab_actions_entries(),
            Which::ItemActions => return self.item_actions_entries(),
            Which::NewItem => return self.new_item_entries(),
            Which::SlideActions => return self.slide_action_entries(),
            Which::Present => return self.present_entries(),
            Which::Insert => return self.insert_entries(),
            Which::App => {}
        }
        let has_doc = self.doc().is_some();
        let mut v = vec![
            Entry::item(tr!("shell.home_tab"), Cmd::Home),
            Entry::Rule,
            Entry::SubKinds {
                label: tr!("menu.new"),
                first: Vec::new(),
                make: Cmd::New,
            },
            Entry::item(tr!("menu.new_from_template"), Cmd::Gallery),
            Entry::item(tr!("menu.open_or_import"), Cmd::Open),
        ];
        let recent: Vec<(String, Cmd)> = self
            .settings
            .recent
            .iter()
            .take(8)
            .map(|r| {
                let name = r
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let path: PathBuf = r.path.clone();
                (name, Cmd::OpenRecent(path))
            })
            .collect();
        if !recent.is_empty() {
            v.push(Entry::Sub {
                label: tr!("menu.open_recent"),
                items: recent,
            });
        }
        v.push(Entry::Sub {
            label: tr!("menu.import"),
            items: crate::workspace::imports::import_commands(),
        });
        if has_doc {
            v.push(Entry::Rule);
            v.push(Entry::item(tr!("menu.save"), Cmd::Save));
            v.push(Entry::item(tr!("menu.save_as"), Cmd::SaveAs));
            if self.offers(&Cmd::SaveTemplate) {
                v.push(Entry::item(tr!("menu.save_template"), Cmd::SaveTemplate));
            }
            v.push(Entry::Sub {
                label: tr!("menu.export_image"),
                items: [
                    (tr!("menu.export_png").to_string(), Cmd::ExportPng),
                    (tr!("menu.export_svg").to_string(), Cmd::ExportSvg),
                    (tr!("menu.export_pdf").to_string(), Cmd::ExportPdf),
                    (tr!("menu.export_drawio").to_string(), Cmd::ExportDrawio),
                    (tr!("menu.export_visio").to_string(), Cmd::ExportVisio),
                    (
                        tr!("menu.export_powerpoint").to_string(),
                        Cmd::ExportPowerPoint,
                    ),
                    (
                        tr!("menu.export_excalidraw").to_string(),
                        Cmd::ExportExcalidraw,
                    ),
                ]
                .into_iter()
                .filter(|(_, cmd)| self.offers(cmd))
                .collect(),
            });
            let texts: Vec<_> =
                crate::workspace::exports::TextExport::all(self.doc().map(|d| d.diagram.kind))
                    .into_iter()
                    .map(|f| (format!("{}…", f.label()), Cmd::ExportText(f)))
                    .filter(|(_, cmd)| self.offers(cmd))
                    .collect();
            if !texts.is_empty() {
                v.push(Entry::Sub {
                    label: tr!("menu.export_code"),
                    items: texts,
                });
            }
            v.push(Entry::item(tr!("menu.compare"), Cmd::Compare));
            #[cfg(not(target_family = "wasm"))]
            v.push(Entry::item(
                tr!("menu.version_history"),
                Cmd::VersionHistory,
            ));
            v.push(Entry::item(tr!("menu.print"), Cmd::Print));
            v.push(Entry::item(tr!("menu.close_tab"), Cmd::Close));
            v.push(Entry::Rule);
            v.push(Entry::item(tr!("menu.undo"), Cmd::Undo));
            v.push(Entry::item(tr!("menu.redo"), Cmd::Redo));
            v.push(Entry::item(tr!("menu.select_all"), Cmd::SelectAll));
            self.push_style_entries(&mut v);
            v.push(Entry::item(tr!("menu.insert_picture"), Cmd::InsertPicture));
            v.push(Entry::SubKinds {
                label: tr!("menu.add_model"),
                first: vec![
                    (tr!("paper.kind").to_string(), Cmd::AddPaper),
                    (tr!("slides.kind").to_string(), Cmd::AddPresentation),
                ],
                make: Cmd::AddModel,
            });
        }
        v.push(Entry::Rule);
        v.push(Entry::Sub {
            label: tr!("menu.language"),
            items: cardinal_i18n::languages()
                .iter()
                .map(|code| {
                    (
                        cardinal_i18n::language_name(code).to_string(),
                        Cmd::Language(code),
                    )
                })
                .collect(),
        });
        v.push(Entry::item(tr!("menu.all_commands"), Cmd::Palette));
        v.push(Entry::item(tr!("menu.settings"), Cmd::Settings));
        v.push(Entry::item(tr!("menu.about"), Cmd::About));
        v
    }

    pub(super) fn recent_entries(&self) -> Vec<Entry> {
        let Some(path) = self.recent_menu.clone() else {
            return Vec::new();
        };
        let current = self.space_index();
        let others: Vec<(usize, String)> = self
            .space_labels()
            .into_iter()
            .enumerate()
            .filter(|(i, _)| current != Some(*i))
            .collect();
        let send = |copy: bool| -> Vec<(String, Cmd)> {
            others
                .iter()
                .map(|(i, label)| (label.clone(), Cmd::SendToSpace(path.clone(), *i, copy)))
                .collect()
        };
        let mut entries = vec![
            Entry::item(tr!("menu.recent_open"), Cmd::OpenRecent(path.clone())),
            Entry::item(tr!("menu.recent_reveal"), Cmd::RevealFile(path.clone())),
            Entry::item(tr!("menu.recent_copy_path"), Cmd::CopyPath(path.clone())),
        ];
        if cfg!(not(target_family = "wasm")) && !others.is_empty() {
            entries.push(Entry::Sub {
                label: tr!("menu.space_copy_to"),
                items: send(true),
            });
            entries.push(Entry::Sub {
                label: tr!("menu.space_move_to"),
                items: send(false),
            });
        }
        entries.push(Entry::Rule);
        entries.push(Entry::item(
            tr!("menu.recent_forget"),
            Cmd::ForgetRecent(path.clone()),
        ));
        entries
    }

    /// Copy style with a selection, and once a style is copied, the ways to apply it.
    fn push_style_entries(&self, v: &mut Vec<Entry>) {
        let selected = self.doc().is_some_and(|d| !d.selection.is_empty());
        if selected {
            v.push(Entry::item(tr!("menu.copy_style"), Cmd::CopyStyle(None)));
        }
        if !crate::workspace::editing::style_clip::has_copied_style() {
            return;
        }
        if selected {
            v.push(Entry::item(tr!("menu.paste_style"), Cmd::PasteStyle));
        }
        v.push(Entry::item(
            tr!("menu.apply_style_kind"),
            Cmd::ApplyStyleToKind,
        ));
    }

    pub(super) fn canvas_entries(&self) -> Vec<Entry> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let (x, y) = self.menu_at;
        if let Some(id) = self.menu_locked {
            return vec![
                Entry::item(tr!("menu.unlock"), Cmd::Unlock(Some(id))),
                Entry::item(tr!("menu.copy_style"), Cmd::CopyStyle(Some(id))),
            ];
        }
        let picked: Vec<&cardinal_core::Element> = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .filter(|e| e.is_top_box())
            .collect();
        let mut v = Vec::new();
        if picked.is_empty() {
            let tools: Vec<(String, Cmd)> = Tool::for_kind(doc.diagram.kind)
                .into_iter()
                .filter(|t| !matches!(t, Tool::Select | Tool::Hand | Tool::Link | Tool::Comment))
                .map(|t| (t.label().to_string(), Cmd::InsertAt(t, x, y)))
                .collect();
            v.push(Entry::Sub {
                label: tr!("menu.insert_here"),
                items: tools,
            });
            v.push(Entry::item(tr!("menu.paste"), Cmd::Paste));
            self.push_style_entries(&mut v);
            v.push(Entry::item(tr!("menu.insert_picture"), Cmd::InsertPicture));
            v.push(Entry::Rule);
            v.push(Entry::item(tr!("menu.select_all"), Cmd::SelectAll));
            v.push(Entry::item(tr!("menu.organize"), Cmd::Organize));
            v.push(Entry::item(tr!("menu.fit"), Cmd::Fit));
            v.push(Entry::item(tr!("menu.copy_image_all"), Cmd::CopyImage));
            v.push(Entry::item(tr!("menu.copy_svg_all"), Cmd::CopySvg));
            if doc.diagram.elements.iter().any(|e| e.locked) {
                v.push(Entry::item(tr!("menu.unlock_all"), Cmd::Unlock(None)));
            }
            return v;
        }
        let one = picked.len() == 1;
        let owner = picked.len() == 1 && picked[0].kind.takes_attributes();
        if one {
            v.push(Entry::item(tr!("menu.rename"), Cmd::Rename));
        }
        if self.quick_offer().is_some_and(|o| o.any()) {
            v.push(Entry::item(tr!("menu.quick_actions"), Cmd::QuickActions));
        }
        if one {
            v.push(Entry::item(tr!("menu.properties"), Cmd::Properties));
        }
        if owner {
            v.push(Entry::item(
                tr!("menu.add_attribute"),
                Cmd::InsertAt(Tool::Attribute, x, y),
            ));
        }
        if picked[0].table().is_some() && one {
            v.push(Entry::item(
                tr!("menu.add_field"),
                Cmd::InsertAt(Tool::Field, x, y),
            ));
        }
        if one {
            v.push(Entry::item(
                tr!("menu.connect"),
                Cmd::LinkFrom(picked[0].id),
            ));
            v.extend(link_entries(doc, picked[0]));
        }
        v.push(Entry::Rule);
        v.push(Entry::item(tr!("menu.cut"), Cmd::Cut));
        v.push(Entry::item(tr!("menu.copy"), Cmd::Copy));
        v.push(Entry::item(tr!("menu.copy_drawio"), Cmd::CopyDrawio));
        v.push(Entry::item(
            tr!("menu.copy_excalidraw"),
            Cmd::CopyExcalidraw,
        ));
        v.push(Entry::item(tr!("menu.copy_image"), Cmd::CopyImage));
        v.push(Entry::item(tr!("menu.copy_svg"), Cmd::CopySvg));
        v.push(Entry::item(tr!("menu.export_selection"), Cmd::ExportPng));
        v.push(Entry::item(tr!("menu.duplicate"), Cmd::Duplicate));
        if picked.iter().any(|e| cardinal_core::layout::turns(e)) {
            v.push(Entry::Sub {
                label: tr!("menu.rotate"),
                items: vec![
                    (tr!("menu.rotate_right").to_string(), Cmd::Rotate(Some(90))),
                    (tr!("menu.rotate_left").to_string(), Cmd::Rotate(Some(-90))),
                    (tr!("menu.rotate_half").to_string(), Cmd::Rotate(Some(180))),
                    (tr!("menu.straighten").to_string(), Cmd::Rotate(None)),
                ],
            });
        }
        v.push(Entry::Rule);
        self.push_style_entries(&mut v);
        v.push(Entry::item(tr!("menu.lock"), Cmd::Lock));
        v.push(Entry::item(tr!("menu.save_to_library"), Cmd::SaveToLibrary));
        if !one {
            v.push(Entry::item(tr!("menu.group"), Cmd::Group));
        }
        let groups = picked
            .iter()
            .any(|e| matches!(e.kind, cardinal_core::ElementKind::Group));
        if groups {
            v.push(Entry::item(tr!("menu.ungroup"), Cmd::Ungroup));
        }
        v.push(Entry::Rule);
        if !one {
            v.push(Entry::item(tr!("menu.organize_these"), Cmd::Organize));
        }
        v.push(Entry::item(tr!("menu.new_view"), Cmd::NewView));
        v.push(Entry::Rule);
        v.push(Entry::item(tr!("menu.delete"), Cmd::Delete));
        v
    }
}

/// The submenu that links `element` to a diagram, document or heading, and what follows from a link it has.
fn link_entries(doc: &crate::doc::Document, element: &cardinal_core::Element) -> Vec<Entry> {
    use cardinal_core::refs::LinkTarget;
    let id = element.id;
    let targets: Vec<(String, Cmd)> = doc
        .models()
        .into_iter()
        .filter(|(model, _, _)| *model != doc.active_model)
        .map(|(model, _, name)| (name, LinkTarget::Model(model)))
        .chain(crate::workspace::links::paper_targets(doc))
        .map(|(label, target)| (label, Cmd::SetLink(id, Some(target))))
        .collect();
    let mut entries = Vec::new();
    if !targets.is_empty() {
        entries.push(Entry::Sub {
            label: tr!("menu.link"),
            items: targets,
        });
    }
    if !element.link.is_empty() {
        entries.push(Entry::item(tr!("menu.open_link"), Cmd::FollowLink(id)));
        entries.push(Entry::item(tr!("menu.remove_link"), Cmd::SetLink(id, None)));
    }
    entries
}
