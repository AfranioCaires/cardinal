//! Row lists for the three menus, filtered by what the active document can do.
use super::*;
use cardinal_i18n::tr;
use std::path::PathBuf;

use cardinal_core::DiagramKind;

use cardinal_core::ElementKind;

use crate::panels::palette::Cmd;
use crate::tools::Tool;
use crate::workspace::imports::ImportKind;
use crate::workspace::Workspace;

impl Workspace {
    pub(super) fn menu_entries(&self, which: Which) -> Vec<Entry> {
        match which {
            Which::Canvas => return self.canvas_entries(),
            Which::Recent => return self.recent_entries(),
            Which::App => {}
        }
        let has_doc = self.doc().is_some();
        let mut v = vec![
            Entry::Sub {
                label: tr!("menu.new"),
                items: DiagramKind::ALL
                    .into_iter()
                    .map(|k| (k.label().to_string(), shortcut(k), Cmd::New(k)))
                    .collect(),
            },
            Entry::item(tr!("menu.new_from_template"), "", Cmd::Gallery),
            Entry::item(tr!("menu.open_or_import"), "Ctrl O", Cmd::Open),
        ];
        let recent: Vec<(String, &'static str, Cmd)> = self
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
                (name, "", Cmd::OpenRecent(path))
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
            items: vec![
                (
                    tr!("palette.import_sql").to_string(),
                    "",
                    Cmd::Import(ImportKind::Sql),
                ),
                (
                    tr!("palette.import_prisma").to_string(),
                    "",
                    Cmd::Import(ImportKind::Prisma),
                ),
                (
                    tr!("palette.import_mermaid").to_string(),
                    "",
                    Cmd::Import(ImportKind::Mermaid),
                ),
                (
                    tr!("palette.import_json").to_string(),
                    "",
                    Cmd::Import(ImportKind::Json),
                ),
                (
                    tr!("palette.import_outline").to_string(),
                    "",
                    Cmd::Import(ImportKind::Outline),
                ),
                (
                    tr!("palette.import_bpmn").to_string(),
                    "",
                    Cmd::Import(ImportKind::Bpmn),
                ),
            ]
            .into_iter()
            // Every other tool's files Cardinal reads: draw.io, Excalidraw, Astah, StarUML, Enterprise Architect...
            .chain(
                crate::formats::dialog_filters()
                    .into_iter()
                    .filter(|(n, _)| n != "Cardinal")
                    .map(|(n, exts)| {
                        let mut shown: Vec<String> = Vec::new();
                        for e in exts.iter().map(|e| e.to_lowercase()) {
                            if !shown.contains(&e) {
                                shown.push(e);
                            }
                        }
                        let label = format!("{n} (.{})", shown.join(", ."));
                        (label, "", Cmd::OpenFormat(n))
                    }),
            )
            .collect(),
        });
        if has_doc {
            v.push(Entry::Rule);
            v.push(Entry::item(tr!("menu.save"), "Ctrl S", Cmd::Save));
            v.push(Entry::item(
                tr!("menu.save_as"),
                "Ctrl Shift S",
                Cmd::SaveAs,
            ));
            v.push(Entry::item(
                tr!("menu.save_template"),
                "",
                Cmd::SaveTemplate,
            ));
            v.push(Entry::Sub {
                label: tr!("menu.export_image"),
                items: vec![
                    (tr!("menu.export_png").to_string(), "Ctrl E", Cmd::ExportPng),
                    (tr!("menu.export_svg").to_string(), "", Cmd::ExportSvg),
                    (tr!("menu.export_pdf").to_string(), "", Cmd::ExportPdf),
                    (tr!("menu.export_drawio").to_string(), "", Cmd::ExportDrawio),
                    (
                        tr!("menu.export_excalidraw").to_string(),
                        "",
                        Cmd::ExportExcalidraw,
                    ),
                ],
            });
            let texts: Vec<_> =
                crate::workspace::exports::TextExport::all(self.doc().map(|d| d.diagram.kind))
                    .into_iter()
                    .map(|f| (format!("{}…", f.label()), "", Cmd::ExportText(f)))
                    .collect();
            if !texts.is_empty() {
                v.push(Entry::Sub {
                    label: tr!("menu.export_code"),
                    items: texts,
                });
            }
            v.push(Entry::item(tr!("menu.compare"), "", Cmd::Compare));
            v.push(Entry::item(tr!("menu.print"), "Ctrl P", Cmd::Print));
            v.push(Entry::item(tr!("menu.close_tab"), "Ctrl W", Cmd::Close));
            v.push(Entry::Rule);
            v.push(Entry::item(tr!("menu.undo"), "Ctrl Z", Cmd::Undo));
            v.push(Entry::item(tr!("menu.redo"), "Ctrl Y", Cmd::Redo));
            v.push(Entry::item(
                tr!("menu.select_all"),
                "Ctrl A",
                Cmd::SelectAll,
            ));
            v.push(Entry::item(
                tr!("menu.insert_picture"),
                "",
                Cmd::InsertPicture,
            ));
            v.push(Entry::Sub {
                label: tr!("menu.add_model"),
                items: DiagramKind::ALL
                    .into_iter()
                    .map(|k| (k.label().to_string(), "", Cmd::AddModel(k)))
                    .collect(),
            });
        }
        v.push(Entry::Rule);
        v.push(Entry::Sub {
            label: tr!("menu.language"),
            items: cardinal_i18n::languages()
                .iter()
                .map(|code| {
                    let mark = if *code == cardinal_i18n::language() {
                        "✓"
                    } else {
                        ""
                    };
                    (
                        cardinal_i18n::language_name(code).to_string(),
                        mark,
                        Cmd::Language(code),
                    )
                })
                .collect(),
        });
        v.push(Entry::item(
            tr!("menu.all_commands"),
            "Ctrl K",
            Cmd::Palette,
        ));
        v.push(Entry::item(tr!("menu.settings"), "Ctrl ,", Cmd::Settings));
        v.push(Entry::item(tr!("menu.about"), "", Cmd::About));
        v
    }

    pub(super) fn recent_entries(&self) -> Vec<Entry> {
        let Some(p) = self.recent_menu.clone() else {
            return Vec::new();
        };
        vec![
            Entry::item(tr!("menu.recent_open"), "", Cmd::OpenRecent(p.clone())),
            Entry::item(tr!("menu.recent_reveal"), "", Cmd::RevealFile(p.clone())),
            Entry::item(tr!("menu.recent_copy_path"), "", Cmd::CopyPath(p.clone())),
            Entry::Rule,
            Entry::item(tr!("menu.recent_forget"), "", Cmd::ForgetRecent(p)),
        ]
    }

    pub(super) fn canvas_entries(&self) -> Vec<Entry> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let (x, y) = self.menu_at;
        if let Some(id) = self.menu_locked {
            return vec![
                Entry::item(tr!("menu.unlock"), "", Cmd::Unlock(Some(id))),
                Entry::item(tr!("menu.copy_style"), "", Cmd::CopyStyle(Some(id))),
            ];
        }
        let picked: Vec<&cardinal_core::Element> = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .filter(|e| crate::canvas::guides::is_shape(e))
            .collect();
        let mut v = Vec::new();
        if picked.is_empty() {
            let tools: Vec<(String, &'static str, Cmd)> = Tool::for_kind(doc.diagram.kind)
                .into_iter()
                .filter(|t| !matches!(t, Tool::Select | Tool::Hand | Tool::Link | Tool::Comment))
                .map(|t| (t.label().to_string(), "", Cmd::InsertAt(t, x, y)))
                .collect();
            v.push(Entry::Sub {
                label: tr!("menu.insert_here"),
                items: tools,
            });
            v.push(Entry::item(tr!("menu.paste"), "Ctrl V", Cmd::Paste));
            v.push(Entry::item(
                tr!("menu.insert_picture"),
                "",
                Cmd::InsertPicture,
            ));
            v.push(Entry::Rule);
            v.push(Entry::item(
                tr!("menu.select_all"),
                "Ctrl A",
                Cmd::SelectAll,
            ));
            v.push(Entry::item(tr!("menu.organize"), "Ctrl L", Cmd::Organize));
            v.push(Entry::item(tr!("menu.fit"), "Ctrl 0", Cmd::Fit));
            v.push(Entry::item(
                tr!("menu.copy_image_all"),
                "Ctrl Alt C",
                Cmd::CopyImage,
            ));
            if doc.diagram.elements.iter().any(|e| e.locked) {
                v.push(Entry::item(tr!("menu.unlock_all"), "", Cmd::Unlock(None)));
            }
            return v;
        }
        let one = picked.len() == 1;
        let owner = picked.len() == 1
            && matches!(
                picked[0].kind,
                ElementKind::Entity | ElementKind::Relationship | ElementKind::AssociativeEntity
            );
        if one {
            v.push(Entry::item(tr!("menu.rename"), "F2", Cmd::Rename));
        }
        if self.quick_offer().is_some_and(|o| o.any()) {
            v.push(Entry::item(
                tr!("menu.quick_actions"),
                "",
                Cmd::QuickActions,
            ));
        }
        if one {
            v.push(Entry::item(tr!("menu.properties"), "", Cmd::Properties));
        }
        if owner {
            v.push(Entry::item(
                tr!("menu.add_attribute"),
                "",
                Cmd::InsertAt(Tool::Attribute, x, y),
            ));
        }
        if picked[0].table().is_some() && one {
            v.push(Entry::item(
                tr!("menu.add_field"),
                "",
                Cmd::InsertAt(Tool::Field, x, y),
            ));
        }
        if one {
            v.push(Entry::item(
                tr!("menu.connect"),
                "",
                Cmd::LinkFrom(picked[0].id),
            ));
        }
        v.push(Entry::Rule);
        v.push(Entry::item(tr!("menu.cut"), "Ctrl X", Cmd::Cut));
        v.push(Entry::item(tr!("menu.copy"), "Ctrl C", Cmd::Copy));
        v.push(Entry::item(tr!("menu.copy_drawio"), "", Cmd::CopyDrawio));
        v.push(Entry::item(
            tr!("menu.copy_excalidraw"),
            "",
            Cmd::CopyExcalidraw,
        ));
        v.push(Entry::item(
            tr!("menu.copy_image"),
            "Ctrl Alt C",
            Cmd::CopyImage,
        ));
        v.push(Entry::item(
            tr!("menu.export_selection"),
            "Ctrl E",
            Cmd::ExportPng,
        ));
        v.push(Entry::item(tr!("menu.duplicate"), "Ctrl D", Cmd::Duplicate));
        if picked.iter().any(|e| cardinal_core::layout::turns(e)) {
            v.push(Entry::Sub {
                label: tr!("menu.rotate"),
                items: vec![
                    (
                        tr!("menu.rotate_right").to_string(),
                        "Ctrl R",
                        Cmd::Rotate(Some(90)),
                    ),
                    (
                        tr!("menu.rotate_left").to_string(),
                        "Ctrl Shift R",
                        Cmd::Rotate(Some(-90)),
                    ),
                    (
                        tr!("menu.rotate_half").to_string(),
                        "",
                        Cmd::Rotate(Some(180)),
                    ),
                    (tr!("menu.straighten").to_string(), "", Cmd::Rotate(None)),
                ],
            });
        }
        v.push(Entry::Rule);
        v.push(Entry::item(
            tr!("menu.copy_style"),
            "Ctrl Shift C",
            Cmd::CopyStyle(None),
        ));
        if crate::workspace::editing::style_clip::has_copied_style() {
            v.push(Entry::item(
                tr!("menu.paste_style"),
                "Ctrl Shift V",
                Cmd::PasteStyle,
            ));
        }
        v.push(Entry::item(tr!("menu.lock"), "Ctrl Alt L", Cmd::Lock));
        v.push(Entry::item(
            tr!("menu.save_to_library"),
            "",
            Cmd::SaveToLibrary,
        ));
        if !one {
            v.push(Entry::item(tr!("menu.group"), "Ctrl G", Cmd::Group));
        }
        let groups = picked
            .iter()
            .any(|e| matches!(e.kind, cardinal_core::ElementKind::Group));
        if groups {
            v.push(Entry::item(
                tr!("menu.ungroup"),
                "Ctrl Shift U",
                Cmd::Ungroup,
            ));
        }
        v.push(Entry::Rule);
        if !one {
            v.push(Entry::item(
                tr!("menu.organize_these"),
                "Ctrl L",
                Cmd::Organize,
            ));
        }
        v.push(Entry::item(tr!("menu.new_view"), "", Cmd::NewView));
        v.push(Entry::Rule);
        v.push(Entry::item(tr!("menu.delete"), "Del", Cmd::Delete));
        v
    }
}

/// Keyboard shortcut of the New command for `kind`, if it has one.
fn shortcut(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Conceptual => "Ctrl N",
        DiagramKind::Logical => "Ctrl Shift N",
        _ => "",
    }
}
