//! Candidate rows for the palette: static commands filtered by the active diagram kind, element jumps and recent files.
use super::*;

pub(super) struct Item {
    pub(super) label: String,
    pub(super) hint: String,
    pub(super) cmd: Cmd,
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
        // A row shows `note` on its right, or the command's shortcut when there is no note.
        let mut add_noted = |label: &str, note: &str, cmd: Cmd| {
            let hint = match note {
                "" => crate::workspace::actions::hint(&cmd),
                n => n.to_string(),
            };
            v.push(Item {
                label: label.to_string(),
                hint,
                cmd,
            })
        };
        macro_rules! add {
            ($label:expr, $cmd:expr $(,)?) => {
                add_noted($label, "", $cmd)
            };
        }
        let doc = self.doc();
        let kind = doc.map(|d| d.diagram.kind);
        if let Some(label) = self.primary_label() {
            add!(label, Cmd::Primary);
        }
        let panels = if doc.is_some() && !self.paper_is_open() && !self.slides_open() {
            self.side_panels()
        } else {
            Vec::new()
        };
        if panels.contains(&Side::Check) {
            if kind.is_some_and(DiagramKind::is_relational) {
                add!(tr!("palette.check_model"), Cmd::Side(Side::Check));
            } else {
                add!(tr!("palette.check_diagram"), Cmd::Side(Side::Check));
            }
        }
        if panels.contains(&Side::Text) {
            add!(tr!("palette.edit_as_text"), Cmd::Side(Side::Text));
            add!(tr!("palette.edit_as_mermaid"), Cmd::SideMermaid);
        }
        if panels.contains(&Side::Comments) {
            add!(tr!("palette.comments"), Cmd::Side(Side::Comments));
        }
        for diagram_kind in DiagramKind::ALL {
            add!(
                &tr!("palette.new_diagram_kind", kind = diagram_kind.label()),
                Cmd::New(diagram_kind),
            );
        }
        add!(tr!("palette.gallery"), Cmd::Gallery);
        add!(tr!("palette.insert_picture"), Cmd::InsertPicture);
        for template in crate::templates::Template::ALL {
            add!(
                &tr!("palette.template", name = template.label()),
                Cmd::Template(template),
            );
        }
        add!(tr!("palette.open"), Cmd::Open);
        add!(tr!("menu.space_rename"), Cmd::RenameSpace);
        if cfg!(not(target_family = "wasm")) {
            add!(tr!("menu.space_search"), Cmd::SearchSpace);
        }
        for (label, cmd) in crate::workspace::imports::import_commands() {
            add!(&label, cmd);
        }
        add!(tr!("palette.import_database"), Cmd::Connect);
        if doc.is_some() {
            add!(tr!("palette.save"), Cmd::Save);
            add!(tr!("palette.save_as"), Cmd::SaveAs);
            add!(tr!("palette.export_png"), Cmd::ExportPng);
            add!(tr!("palette.copy_image"), Cmd::CopyImage);
            add!(tr!("palette.copy_svg"), Cmd::CopySvg);
            add!(tr!("palette.copy_description"), Cmd::CopyDescription);
            add!(tr!("palette.rotate_right"), Cmd::Rotate(Some(90)));
            add!(tr!("palette.rotate_left"), Cmd::Rotate(Some(-90)),);
            add!(tr!("palette.straighten"), Cmd::Rotate(None));
            add!(tr!("palette.find"), Cmd::Find(false));
            add!(tr!("palette.find_replace"), Cmd::Find(true));
            add!(tr!("palette.export_svg"), Cmd::ExportSvg);
            add!(tr!("palette.export_pdf"), Cmd::ExportPdf);
            for (title, cmd) in [
                (tr!("workspace.export_drawio"), Cmd::ExportDrawio),
                (tr!("workspace.export_visio"), Cmd::ExportVisio),
                (tr!("workspace.export_powerpoint"), Cmd::ExportPowerPoint),
                (tr!("workspace.export_excalidraw"), Cmd::ExportExcalidraw),
            ] {
                add!(&format!("{title}…"), cmd);
            }
            add!(tr!("menu.save_template"), Cmd::SaveTemplate);
            add!(tr!("palette.print"), Cmd::Print);
            if kind.is_some_and(DiagramKind::is_relational) {
                add!(tr!("palette.normalize"), Cmd::Normalize);
            }
            if doc.is_some_and(|d| d.diagram.kind == DiagramKind::Logical) {
                add!(tr!("palette.suggest_conceptual"), Cmd::SuggestConceptual,);
            }
            for export in crate::workspace::exports::TextExport::all(doc.map(|d| d.diagram.kind)) {
                add!(&format!("{}…", export.label()), Cmd::ExportText(export));
            }
            add!(tr!("palette.undo"), Cmd::Undo);
            add!(tr!("palette.redo"), Cmd::Redo);
            add!(tr!("palette.select_all"), Cmd::SelectAll);
            add!(tr!("palette.delete_selection"), Cmd::Delete);
            if doc.is_some_and(|d| !d.selection.is_empty()) {
                add!(tr!("palette.copy_style"), Cmd::CopyStyle(None),);
                add!(tr!("palette.lock_selection"), Cmd::Lock);
                add!(tr!("palette.save_to_library"), Cmd::SaveToLibrary);
            }
            if doc.is_some_and(|d| d.selection.len() > 1) {
                add!(tr!("palette.group"), Cmd::Group);
            }
            if doc.is_some_and(|d| {
                d.selection
                    .iter()
                    .any(|id| crate::workspace::editing::is_group(d, *id))
            }) {
                add!(tr!("palette.ungroup"), Cmd::Ungroup);
            }
            let first = doc.and_then(|d| d.selection.first().and_then(|id| d.diagram.get(*id)));
            if let Some(element) = first.filter(|e| e.is_top_box()) {
                let label = [
                    tr!("palette.make_container"),
                    tr!("palette.unmake_container"),
                ][element.container as usize];
                add!(label, Cmd::Container(!element.container));
            }
            if crate::workspace::editing::style_clip::has_copied_style() {
                add!(tr!("palette.paste_style"), Cmd::PasteStyle);
                add!(tr!("palette.apply_style_kind"), Cmd::ApplyStyleToKind);
            }
            if doc.is_some_and(|d| d.diagram.elements.iter().any(|e| e.locked)) {
                add!(tr!("palette.unlock_all"), Cmd::Unlock(None));
            }
            add!(tr!("palette.fit"), Cmd::Fit);
            add!(tr!("palette.organize"), Cmd::Organize);
            add!(tr!("palette.tidy"), Cmd::Tidy);
            let picked = doc.map_or(0, |d| d.selection.len());
            for arrange in cardinal_core::layout::guides::Arrange::ALL
                .into_iter()
                .filter(|a| picked >= a.needs())
            {
                add_noted(
                    arrange.label(),
                    tr!("palette.hint_selection"),
                    Cmd::Arrange(arrange),
                );
            }
            add!(
                if self.settings.side_hidden {
                    tr!("palette.show_side_panel")
                } else {
                    tr!("palette.hide_side_panel")
                },
                Cmd::SidePanel,
            );
            add!(tr!("palette.close_tab"), Cmd::Close);
            if let Some(k) = kind {
                for tool in Tool::for_kind(k) {
                    add_noted(
                        &tr!("palette.tool", tool = tool.label()),
                        tool.key(),
                        Cmd::Tool(tool),
                    );
                }
            }
        }
        if let Some(doc) =
            doc.filter(|d| d.active_paper.is_none() && d.active_presentation.is_none())
        {
            add!(tr!("palette.where_used_diagram"), Cmd::WhereUsed(None));
            let picked = match doc.selection[..] {
                [id] => doc.diagram.get(id).filter(|e| !e.kind.is_line()),
                _ => None,
            };
            if let Some(element) = picked {
                add!(
                    &tr!(
                        "palette.where_used_element",
                        name = crate::workspace::links::element_name(element)
                    ),
                    Cmd::WhereUsed(Some(element.id)),
                );
            }
        }
        if let Some(doc) = doc {
            for (id, kind, name) in doc.models() {
                if &id != doc.open_item() {
                    add_noted(
                        &tr!("palette.go_to_model", name = name),
                        (crate::kinds::ui(kind).chip)(),
                        Cmd::SwitchModel(id),
                    );
                }
            }
            for (id, name) in doc.papers() {
                if Some(&id) != doc.active_paper.as_ref() {
                    add_noted(
                        &tr!("palette.go_to_model", name = name),
                        tr!("shell.chip.paper"),
                        Cmd::SwitchModel(id),
                    );
                }
            }
            for (id, name) in doc.presentations() {
                if Some(&id) != doc.active_presentation.as_ref() {
                    add_noted(
                        &tr!("palette.go_to_model", name = name),
                        tr!("shell.chip.presentation"),
                        Cmd::SwitchModel(id),
                    );
                }
            }
            add!(tr!("palette.new_view"), Cmd::NewView);
            let model = doc.project_ref().model(&doc.active_model);
            for v in model.map(|m| m.views.as_slice()).unwrap_or_default() {
                add!(
                    &tr!("palette.view", name = v.name),
                    Cmd::View(Some(v.id.clone())),
                );
            }
            if doc.view.is_some() {
                add!(tr!("palette.show_whole_diagram"), Cmd::View(None));
                add!(tr!("palette.remove_view"), Cmd::RemoveView);
            }
            for diagram_kind in DiagramKind::ALL {
                add!(
                    &tr!("palette.add_kind_to_project", kind = diagram_kind.label()),
                    Cmd::AddModel(diagram_kind),
                );
            }
            add!(
                &tr!("palette.add_kind_to_project", kind = tr!("paper.kind")),
                Cmd::AddPaper,
            );
            add!(
                &tr!("palette.add_kind_to_project", kind = tr!("slides.kind")),
                Cmd::AddPresentation,
            );
            if doc.active_presentation.is_some() {
                add!(tr!("slides.present.start"), Cmd::Present(true));
                add!(tr!("slides.present.here"), Cmd::Present(false));
                add!(tr!("slides.present.presenter"), Cmd::PresentWithNotes);
                add!(tr!("slides.remove_presentation"), Cmd::RemoveModel);
            } else if doc.active_paper.is_some() {
                add!(tr!("palette.remove_paper"), Cmd::RemoveModel);
            } else if doc.models().len() > 1 {
                add!(tr!("palette.remove_model"), Cmd::RemoveModel);
            }
        }
        add!(
            if self.theme.tokens.dark {
                tr!("palette.theme_to_light")
            } else {
                tr!("palette.theme_to_dark")
            },
            Cmd::Theme,
        );
        let look = self.theme.appearance.clone();
        for family in crate::themes::FAMILIES
            .iter()
            .filter(|f| f.id != look.family)
        {
            add!(
                &tr!("palette.theme_family", name = family.name),
                Cmd::Family(family.id),
            );
        }
        for mode in crate::themes::Mode::ALL
            .into_iter()
            .filter(|m| *m != look.mode)
        {
            add!(
                &tr!("palette.theme_mode", mode = mode.name().to_lowercase()),
                Cmd::Mode(mode),
            );
        }
        for accent in look.family().accents.iter().filter(|a| a.id != look.accent) {
            add!(
                &tr!("palette.accent", name = accent.label().to_lowercase()),
                Cmd::Accent(accent.id),
            );
        }
        add!(tr!("palette.about"), Cmd::About);
        add!(tr!("palette.settings"), Cmd::Settings);
        add!(tr!("palette.project_panel"), Cmd::ProjectPanel);
        add!(
            if self.settings.snap_off {
                tr!("palette.snap_on")
            } else {
                tr!("palette.snap_off")
            },
            Cmd::Snap,
        );
        let current = self.settings.background();
        for background in crate::settings::Background::ALL
            .into_iter()
            .filter(|b| *b != current)
        {
            add!(
                &tr!(
                    "palette.background",
                    name = background.label().to_lowercase()
                ),
                Cmd::Background(background),
            );
        }
        add!(
            if self.settings.hide_minimap {
                tr!("palette.show_minimap")
            } else {
                tr!("palette.hide_minimap")
            },
            Cmd::Minimap,
        );
        if self.doc().is_some() {
            add!(tr!("palette.compare"), Cmd::Compare);
            #[cfg(not(target_family = "wasm"))]
            add!(tr!("palette.version_history"), Cmd::VersionHistory);
        }
        let board = |d: &cardinal_core::Diagram| d.kind.spec().whiteboard;
        if let Some(doc) = self.doc().filter(|doc| !board(&doc.diagram)) {
            add!(
                if doc.diagram.sketched() {
                    tr!("palette.draw_precise")
                } else {
                    tr!("palette.draw_by_hand")
                },
                Cmd::Sketch,
            );
        }
        add!(
            if self.settings.hide_pins {
                tr!("palette.show_pins")
            } else {
                tr!("palette.hide_pins")
            },
            Cmd::Pins,
        );
        add!(
            if self.settings.floating_tools {
                tr!("palette.tool_rail")
            } else {
                tr!("palette.floating_tools")
            },
            Cmd::FloatingTools,
        );
        add!(
            if self.settings.tool_rail == crate::settings::RailMode::Wide {
                tr!("palette.hide_tool_names")
            } else {
                tr!("palette.show_tool_names")
            },
            Cmd::ToolNames,
        );
        add!(
            if self.settings.frame_meter {
                tr!("palette.hide_frame_meter")
            } else {
                tr!("palette.show_frame_meter")
            },
            Cmd::FrameMeter,
        );
        for mode in crate::settings::RailMode::ALL {
            add!(
                &tr!("palette.rail_mode", name = mode.label()),
                Cmd::Rail(mode),
            );
        }
        add!(tr!("palette.onboarding"), Cmd::Onboarding);
        if self.recovered > 0 {
            add!(tr!("palette.recover"), Cmd::Recover);
        }
        for recent in &self.settings.recent {
            let name = recent
                .path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();
            add_noted(
                &tr!("palette.open_recent", name = name),
                if recent.imported { "brModelo 3" } else { "" },
                Cmd::OpenRecent(recent.path.clone()),
            );
        }
        v.retain(|item| self.offers(&item.cmd));
        v
    }

    pub(super) fn filtered(&self, cx: &gpui::App) -> Vec<Item> {
        let query = self
            .palette
            .as_ref()
            .map(|p| p.command.read(cx).query(cx).to_string())
            .unwrap_or_default();
        let query = cardinal_core::text::fold(&query);
        let words: Vec<&str> = query.split_whitespace().collect();
        let uses = self.palette.as_ref().and_then(|p| p.uses.as_ref());
        let mut items = match uses {
            Some(uses) => uses
                .places
                .iter()
                .map(|(label, kind, place)| Item {
                    label: label.clone(),
                    hint: (*kind).to_string(),
                    cmd: Cmd::ShowUse(place.clone()),
                })
                .collect(),
            None => self.palette_items(),
        };
        if uses.is_none() && query.trim().chars().count() > 1 {
            items.extend(self.element_items());
        }
        items
            .into_iter()
            .filter(|it| {
                let text = cardinal_core::text::fold(&it.label);
                words.iter().all(|w| text.contains(w))
            })
            .collect()
    }
}
