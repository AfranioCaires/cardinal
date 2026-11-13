//! Candidate rows for the palette: static commands filtered by the active diagram kind, element jumps and recent files.
use super::*;

pub(super) struct Item {
    pub(super) label: String,
    pub(super) hint: String,
    pub(super) cmd: Cmd,
}

/// Lowercases the first letter of a kind name for use mid-sentence, keeping acronyms such as `UML` or `WBS`.
fn in_sentence(label: &str) -> String {
    let first = label.split_whitespace().next().unwrap_or("");
    if first.chars().count() > 1 && first.chars().all(|c| !c.is_lowercase()) {
        return label.to_string();
    }
    let mut c = label.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

impl Workspace {
    pub(super) fn element_items(&self) -> Vec<Item> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        doc.diagram
            .elements
            .iter()
            .filter(|e| !e.kind.is_line() && !e.text.trim().is_empty())
            .map(|e| Item {
                label: e.text.replace('\n', " "),
                hint: e.kind.label().to_string(),
                cmd: Cmd::Reveal(e.id),
            })
            .collect()
    }

    pub(super) fn palette_items(&self) -> Vec<Item> {
        let mut v = Vec::new();
        let mut add = |label: &str, hint: &str, cmd: Cmd| {
            v.push(Item {
                label: label.to_string(),
                hint: hint.to_string(),
                cmd,
            })
        };
        let doc = self.doc();
        let kind = doc.map(|d| d.diagram.kind);
        if kind == Some(DiagramKind::Conceptual) {
            add(tr!("palette.to_logical"), "Ctrl ↵", Cmd::Primary);
        }
        if kind == Some(DiagramKind::Logical) {
            add(tr!("palette.generate_sql"), "Ctrl ↵", Cmd::Side(Side::Sql));
        }
        if matches!(kind, Some(DiagramKind::Conceptual | DiagramKind::Logical)) {
            add(tr!("palette.check_model"), "", Cmd::Side(Side::Check));
            add(tr!("palette.edit_as_text"), "", Cmd::Side(Side::Text));
            add(tr!("palette.edit_as_mermaid"), "", Cmd::SideMermaid);
            add(tr!("palette.comments"), "", Cmd::Side(Side::Comments));
        }
        add(
            tr!("palette.new_conceptual"),
            "Ctrl N",
            Cmd::New(DiagramKind::Conceptual),
        );
        add(
            tr!("palette.new_logical"),
            "Ctrl Shift N",
            Cmd::New(DiagramKind::Logical),
        );
        for k in DiagramKind::SHAPE_KINDS {
            add(
                &tr!("palette.new_diagram_kind", kind = in_sentence(k.label())),
                "",
                Cmd::New(k),
            );
        }
        add(tr!("palette.gallery"), "", Cmd::Gallery);
        add(tr!("palette.insert_picture"), "", Cmd::InsertPicture);
        for s in crate::templates::Template::ALL {
            add(
                &tr!("palette.template", name = s.label()),
                "",
                Cmd::Template(s),
            );
        }
        add(tr!("palette.open"), "Ctrl O", Cmd::Open);
        add(
            tr!("palette.import_sql"),
            "",
            Cmd::Import(crate::workspace::imports::ImportKind::Sql),
        );
        add(
            tr!("palette.import_prisma"),
            "",
            Cmd::Import(crate::workspace::imports::ImportKind::Prisma),
        );
        add(
            tr!("palette.import_mermaid"),
            "",
            Cmd::Import(crate::workspace::imports::ImportKind::Mermaid),
        );
        add(
            tr!("palette.import_json"),
            "",
            Cmd::Import(crate::workspace::imports::ImportKind::Json),
        );
        add(
            tr!("palette.import_outline"),
            "",
            Cmd::Import(crate::workspace::imports::ImportKind::Outline),
        );
        add(
            tr!("palette.import_bpmn"),
            "",
            Cmd::Import(crate::workspace::imports::ImportKind::Bpmn),
        );

        add(tr!("palette.import_database"), "", Cmd::Connect);
        if doc.is_some() {
            add(tr!("palette.save"), "Ctrl S", Cmd::Save);
            add(tr!("palette.save_as"), "Ctrl Shift S", Cmd::SaveAs);
            add(tr!("palette.export_png"), "Ctrl E", Cmd::ExportPng);
            add(tr!("palette.copy_image"), "Ctrl Alt C", Cmd::CopyImage);
            add(tr!("palette.rotate_right"), "Ctrl R", Cmd::Rotate(Some(90)));
            add(
                tr!("palette.rotate_left"),
                "Ctrl Shift R",
                Cmd::Rotate(Some(-90)),
            );
            add(tr!("palette.straighten"), "", Cmd::Rotate(None));
            add(tr!("palette.find"), "Ctrl F", Cmd::Find(false));
            add(tr!("palette.find_replace"), "Ctrl H", Cmd::Find(true));
            add(tr!("palette.export_svg"), "", Cmd::ExportSvg);
            add(tr!("palette.export_pdf"), "", Cmd::ExportPdf);
            add(tr!("palette.print"), "Ctrl P", Cmd::Print);
            if matches!(kind, Some(DiagramKind::Conceptual | DiagramKind::Logical)) {
                add(tr!("palette.normalize"), "", Cmd::Normalize);
            }
            if doc.is_some_and(|d| d.diagram.kind == DiagramKind::Logical) {
                add(
                    tr!("palette.suggest_conceptual"),
                    "",
                    Cmd::SuggestConceptual,
                );
            }
            for f in crate::workspace::exports::TextExport::all(doc.map(|d| d.diagram.kind)) {
                add(&format!("{}…", f.label()), "", Cmd::ExportText(f));
            }
            add(tr!("palette.undo"), "Ctrl Z", Cmd::Undo);
            add(tr!("palette.redo"), "Ctrl Y", Cmd::Redo);
            add(tr!("palette.select_all"), "Ctrl A", Cmd::SelectAll);
            add(tr!("palette.delete_selection"), "Delete", Cmd::Delete);
            if doc.is_some_and(|d| !d.selection.is_empty()) {
                add(
                    tr!("palette.copy_style"),
                    "Ctrl Shift C",
                    Cmd::CopyStyle(None),
                );
                add(tr!("palette.lock_selection"), "Ctrl Alt L", Cmd::Lock);
                add(tr!("palette.save_to_library"), "", Cmd::SaveToLibrary);
            }
            if doc.is_some_and(|d| d.selection.len() > 1) {
                add(tr!("palette.group"), "Ctrl G", Cmd::Group);
            }
            if doc.is_some_and(|d| {
                d.selection
                    .iter()
                    .any(|id| crate::workspace::editing::is_group(d, *id))
            }) {
                add(tr!("palette.ungroup"), "Ctrl Shift U", Cmd::Ungroup);
            }
            let first = doc.and_then(|d| d.selection.first().and_then(|id| d.diagram.get(*id)));
            if let Some(e) = first.filter(|e| e.kind.can_contain() && e.parent.is_none()) {
                let label = [
                    tr!("palette.make_container"),
                    tr!("palette.unmake_container"),
                ][e.container as usize];
                add(label, "", Cmd::Container(!e.container));
            }
            if crate::workspace::editing::style_clip::has_copied_style() {
                add(tr!("palette.paste_style"), "Ctrl Shift V", Cmd::PasteStyle);
            }
            if doc.is_some_and(|d| d.diagram.elements.iter().any(|e| e.locked)) {
                add(tr!("palette.unlock_all"), "", Cmd::Unlock(None));
            }
            add(tr!("palette.fit"), "Ctrl 0", Cmd::Fit);
            add(tr!("palette.organize"), "Ctrl L", Cmd::Organize);
            add(tr!("palette.tidy"), "Ctrl Shift L", Cmd::Tidy);
            let picked = doc.map_or(0, |d| d.selection.len());
            for a in crate::canvas::guides::Arrange::ALL
                .into_iter()
                .filter(|a| picked >= a.needs())
            {
                add(a.label(), tr!("palette.hint_selection"), Cmd::Arrange(a));
            }
            add(
                if self.settings.side_hidden {
                    tr!("palette.show_side_panel")
                } else {
                    tr!("palette.hide_side_panel")
                },
                "Ctrl \\",
                Cmd::SidePanel,
            );
            add(tr!("palette.close_tab"), "Ctrl W", Cmd::Close);
            if let Some(k) = kind {
                for tool in Tool::for_kind(k) {
                    add(
                        &tr!("palette.tool", tool = tool.label()),
                        tool.key(),
                        Cmd::Tool(tool),
                    );
                }
            }
        }
        if let Some(d) = doc {
            for (id, kind, name) in d.models() {
                if id != d.active_model {
                    add(
                        &tr!("palette.go_to_model", name = name),
                        crate::shell::models::kind_chip(kind),
                        Cmd::SwitchModel(id),
                    );
                }
            }
            add(tr!("palette.new_view"), "", Cmd::NewView);
            let model = d.project_ref().model(&d.active_model);
            for v in model.map(|m| m.views.as_slice()).unwrap_or_default() {
                add(
                    &tr!("palette.view", name = v.name),
                    "",
                    Cmd::View(Some(v.id.clone())),
                );
            }
            if d.view.is_some() {
                add(tr!("palette.show_whole_diagram"), "", Cmd::View(None));
                add(tr!("palette.remove_view"), "", Cmd::RemoveView);
            }
            add(
                tr!("palette.add_conceptual_model"),
                "",
                Cmd::AddModel(DiagramKind::Conceptual),
            );
            add(
                tr!("palette.add_logical_model"),
                "",
                Cmd::AddModel(DiagramKind::Logical),
            );
            for k in DiagramKind::SHAPE_KINDS {
                add(
                    &tr!("palette.add_kind_to_project", kind = in_sentence(k.label())),
                    "",
                    Cmd::AddModel(k),
                );
            }
            if d.models().len() > 1 {
                add(tr!("palette.remove_model"), "", Cmd::RemoveModel);
            }
        }
        add(
            if self.dark {
                tr!("palette.theme_to_light")
            } else {
                tr!("palette.theme_to_dark")
            },
            "",
            Cmd::Theme,
        );
        let look = self.theme.appearance.clone();
        for f in crate::themes::FAMILIES
            .iter()
            .filter(|f| f.id != look.family)
        {
            add(
                &tr!("palette.theme_family", name = f.name),
                "",
                Cmd::Family(f.id),
            );
        }
        for m in crate::themes::Mode::ALL
            .into_iter()
            .filter(|m| *m != look.mode)
        {
            add(
                &tr!("palette.theme_mode", mode = m.name().to_lowercase()),
                "",
                Cmd::Mode(m),
            );
        }
        for a in look.family().accents.iter().filter(|a| a.id != look.accent) {
            add(
                &tr!("palette.accent", name = a.label().to_lowercase()),
                "",
                Cmd::Accent(a.id),
            );
        }
        add(tr!("palette.about"), "", Cmd::About);
        add(tr!("palette.settings"), "Ctrl ,", Cmd::Settings);
        add(
            if self.settings.snap_off {
                tr!("palette.snap_on")
            } else {
                tr!("palette.snap_off")
            },
            "",
            Cmd::Snap,
        );
        let current = self.settings.background();
        for b in crate::io::Background::ALL
            .into_iter()
            .filter(|b| *b != current)
        {
            add(
                &tr!("palette.background", name = b.label().to_lowercase()),
                "",
                Cmd::Background(b),
            );
        }
        add(
            if self.settings.hide_minimap {
                tr!("palette.show_minimap")
            } else {
                tr!("palette.hide_minimap")
            },
            "",
            Cmd::Minimap,
        );
        if self.doc().is_some() {
            add(tr!("palette.compare"), "", Cmd::Compare);
        }
        let board = |d: &cardinal_core::Diagram| d.kind == cardinal_core::DiagramKind::Excalidraw;
        if let Some(doc) = self.doc().filter(|doc| !board(&doc.diagram)) {
            add(
                if crate::render::scene::is_sketch(&doc.diagram) {
                    tr!("palette.draw_precise")
                } else {
                    tr!("palette.draw_by_hand")
                },
                "",
                Cmd::Sketch,
            );
        }
        add(
            if self.settings.hide_pins {
                tr!("palette.show_pins")
            } else {
                tr!("palette.hide_pins")
            },
            "",
            Cmd::Pins,
        );
        add(
            if self.settings.tool_rail == crate::io::RailMode::Wide {
                tr!("palette.hide_tool_names")
            } else {
                tr!("palette.show_tool_names")
            },
            "Ctrl Shift B",
            Cmd::ToolNames,
        );
        for mode in crate::io::RailMode::ALL {
            add(
                &tr!("palette.rail_mode", name = mode.label()),
                "",
                Cmd::Rail(mode),
            );
        }
        add(tr!("palette.onboarding"), "", Cmd::Onboarding);
        if self.recovered > 0 {
            add(tr!("palette.recover"), "", Cmd::Recover);
        }
        for r in &self.settings.recent {
            let name = r
                .path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();
            add(
                &tr!("palette.open_recent", name = name),
                if r.legacy { "brModelo 3" } else { "" },
                Cmd::OpenRecent(r.path.clone()),
            );
        }
        v
    }

    pub(super) fn filtered(&self, cx: &gpui::App) -> Vec<Item> {
        let q = self
            .palette
            .as_ref()
            .map(|p| p.input.read(cx).value().to_string())
            .unwrap_or_default();
        let q = cardinal_core::text::fold(&q);
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut items = self.palette_items();
        if q.trim().chars().count() > 1 {
            items.extend(self.element_items());
        }
        items
            .into_iter()
            .filter(|it| {
                let l = cardinal_core::text::fold(&it.label);
                words.iter().all(|w| l.contains(w))
            })
            .collect()
    }
}
