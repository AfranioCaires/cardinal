//! What the web app's screens around the canvas need from the core: the stored files' names and kinds, new files,
//! renaming, the interface's words in every language, a presentation's slides and a document's PDF.

use std::collections::HashMap;

use cardinal_core::paper::Status;
use cardinal_core::presentation::{self, DiagramCrop, Presentation, SlideLayout};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{format, Diagram, DiagramKind};
use cardinal_editor::doc::Document;
use cardinal_paper::Date;
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{json, palette, Library, Reader};

/// The sheet a slide is shown on in the dark theme, as the phone app shows it: a step above the black around it.
const DARK_SLIDE: &str = "#0A0A0A";

/// The catalog keys the web app shows, handed over in the chosen language by [`strings`].
const KEYS: &[&str] = &[
    "about.license",
    "about.license_value",
    "about.notes.months",
    "about.project_page",
    "about.tagline",
    "canvas.close_tip",
    "canvas.empty_commands",
    "canvas.empty_open",
    "canvas.empty_settings",
    "canvas.empty_title.activity",
    "canvas.empty_title.bpmn",
    "canvas.empty_title.c4",
    "canvas.empty_title.class",
    "canvas.empty_title.conceptual",
    "canvas.empty_title.dfd",
    "canvas.empty_title.document",
    "canvas.empty_title.event_storming",
    "canvas.empty_title.excalidraw",
    "canvas.empty_title.flowchart",
    "canvas.empty_title.free",
    "canvas.empty_title.logical",
    "canvas.empty_title.mind_map",
    "canvas.empty_title.network",
    "canvas.empty_title.org_chart",
    "canvas.empty_title.sequence",
    "canvas.empty_title.state",
    "canvas.empty_title.system_design",
    "canvas.empty_title.tree",
    "canvas.empty_title.use_case",
    "canvas.empty_title.wbs",
    "canvas.empty_title.wireframe",
    "canvas.export_cancel",
    "canvas.export_content",
    "canvas.export_copy",
    "canvas.export_embed",
    "canvas.export_format",
    "canvas.export_pixels",
    "canvas.export_save",
    "canvas.export_scale",
    "canvas.export_selection",
    "canvas.export_selection_n.one",
    "canvas.export_selection_n.other",
    "canvas.export_title",
    "canvas.export_transparent",
    "canvas.export_whole",
    "canvas.find_all_models",
    "canvas.find_next",
    "canvas.find_placeholder",
    "canvas.find_prev",
    "canvas.format.align_center",
    "canvas.format.align_left",
    "canvas.format.align_right",
    "canvas.format.arrow",
    "canvas.format.arrow_end",
    "canvas.format.arrow_none",
    "canvas.format.bigger",
    "canvas.format.bold",
    "canvas.format.clear",
    "canvas.format.color",
    "canvas.format.corners",
    "canvas.format.dash",
    "canvas.format.dash_dashed",
    "canvas.format.dash_solid",
    "canvas.format.highlight",
    "canvas.format.italic",
    "canvas.format.line",
    "canvas.format.smaller",
    "canvas.format.strike",
    "canvas.format.underline",
    "canvas.format.width",
    "canvas.format.wrap",
    "canvas.hide_minimap",
    "canvas.replace",
    "canvas.replace_all",
    "canvas.replace_placeholder",
    "canvas.replace_toggle",
    "check.analyze",
    "check.badge",
    "check.choose_rules",
    "check.hide_rules",
    "check.no_findings",
    "check.no_violations",
    "check.normalization_heading",
    "check.problems",
    "check.proposal_3nf",
    "check.review_heading",
    "check.underlined_key",
    "check.use_selected",
    "comments.anonymous",
    "comments.cancel_reply",
    "comments.comment_model",
    "comments.comment_on",
    "comments.delete",
    "comments.delete_detail.one",
    "comments.delete_detail.other",
    "comments.delete_detail_alone",
    "comments.delete_title",
    "comments.hide_resolved",
    "comments.post",
    "comments.reopen",
    "comments.reply",
    "comments.replying",
    "comments.resolve",
    "comments.show_resolved",
    "core.dfd.gane_sarson",
    "core.dfd.yourdon",
    "core.diagram_kind.activity",
    "core.diagram_kind.bpmn",
    "core.diagram_kind.c4",
    "core.diagram_kind.class",
    "core.diagram_kind.conceptual",
    "core.diagram_kind.dfd",
    "core.diagram_kind.document",
    "core.diagram_kind.event_storming",
    "core.diagram_kind.excalidraw",
    "core.diagram_kind.flowchart",
    "core.diagram_kind.free",
    "core.diagram_kind.logical",
    "core.diagram_kind.mind_map",
    "core.diagram_kind.network",
    "core.diagram_kind.org_chart",
    "core.diagram_kind.sequence",
    "core.diagram_kind.state",
    "core.diagram_kind.system_design",
    "core.diagram_kind.tree",
    "core.diagram_kind.use_case",
    "core.diagram_kind.wbs",
    "core.diagram_kind.wireframe",
    "core.element_kind.text",
    "devmeter.worst",
    "files.bg.dots",
    "files.bg.grid",
    "files.bg.plain",
    "files.rail.compact",
    "files.rail.wide",
    "inspector.add_field_btn",
    "inspector.add_key_btn",
    "inspector.align",
    "inspector.align_bottom",
    "inspector.align_center",
    "inspector.align_left",
    "inspector.align_middle",
    "inspector.align_right",
    "inspector.align_top",
    "inspector.arrange_these",
    "inspector.authorship",
    "inspector.class_content",
    "inspector.color_border",
    "inspector.color_default",
    "inspector.color_fill",
    "inspector.color_line",
    "inspector.color_reset",
    "inspector.color_text",
    "inspector.color_theme",
    "inspector.colors",
    "inspector.command_separator",
    "inspector.constraints",
    "inspector.container",
    "inspector.content",
    "inspector.create_view",
    "inspector.data_dictionary",
    "inspector.delete_field",
    "inspector.diagram_name",
    "inspector.distribute",
    "inspector.fields_n",
    "inspector.format",
    "inspector.format_align",
    "inspector.format_color",
    "inspector.format_highlight",
    "inspector.format_size",
    "inspector.format_style",
    "inspector.group",
    "inspector.horizontal",
    "inspector.layout_auto",
    "inspector.layout_manual",
    "inspector.layout_mode",
    "inspector.line_label",
    "inspector.line_path",
    "inspector.link",
    "inspector.link_element",
    "inspector.link_to",
    "inspector.linked_to",
    "inspector.mind_both",
    "inspector.mind_layout",
    "inspector.mind_right",
    "inspector.move_down",
    "inspector.move_up",
    "inspector.name",
    "inspector.name_prefix",
    "inspector.no_fields",
    "inspector.notation",
    "inspector.notes",
    "inspector.open_link",
    "inspector.ph.author",
    "inspector.ph.dict",
    "inspector.ph.sql_prefix",
    "inspector.primary_key",
    "inspector.rotation",
    "inspector.rotation_reset",
    "inspector.rotation_tip_left",
    "inspector.rotation_tip_right",
    "inspector.selected_field",
    "inspector.service",
    "inspector.service_as_card",
    "inspector.service_as_icon",
    "inspector.service_pick",
    "inspector.service_unbind",
    "inspector.sketch.arrow_curved",
    "inspector.sketch.arrow_elbow",
    "inspector.sketch.arrow_sharp",
    "inspector.sql_generation",
    "inspector.stroke_precise",
    "inspector.stroke_style",
    "inspector.text",
    "inspector.tree_direction",
    "inspector.tree_down",
    "inspector.tree_right",
    "inspector.type",
    "inspector.unique",
    "inspector.vertical",
    "menu.add_attribute",
    "menu.add_field",
    "menu.apply_style_kind",
    "menu.close_tab",
    "menu.connect",
    "menu.copy",
    "menu.copy_drawio",
    "menu.copy_excalidraw",
    "menu.copy_image",
    "menu.copy_image_all",
    "menu.copy_style",
    "menu.copy_svg",
    "menu.copy_svg_all",
    "menu.cut",
    "menu.delete",
    "menu.duplicate",
    "menu.export_code",
    "menu.export_image",
    "menu.export_selection",
    "menu.fit",
    "menu.group",
    "menu.insert_here",
    "menu.link",
    "menu.lock",
    "menu.looks",
    "menu.new_view",
    "menu.open_link",
    "menu.organize",
    "menu.organize_these",
    "menu.paste",
    "menu.paste_style",
    "menu.properties",
    "menu.quick_actions",
    "menu.redo",
    "menu.remove_link",
    "menu.rename",
    "menu.rotate",
    "menu.rotate_half",
    "menu.rotate_left",
    "menu.rotate_right",
    "menu.save_template",
    "menu.save_to_library",
    "menu.select_all",
    "menu.space_rename",
    "menu.straighten",
    "menu.undo",
    "menu.ungroup",
    "menu.unlock",
    "menu.unlock_all",
    "palette.about",
    "palette.accent",
    "palette.check_diagram",
    "palette.check_model",
    "palette.close_tab",
    "palette.comments",
    "palette.compare",
    "palette.delete_selection",
    "palette.edit_as_text",
    "palette.export_pdf",
    "palette.export_png",
    "palette.export_svg",
    "palette.find",
    "palette.find_replace",
    "palette.floating_tools",
    "palette.go_to_model",
    "palette.hide_frame_meter",
    "palette.new_diagram_kind",
    "palette.new_view",
    "palette.no_match",
    "palette.open",
    "palette.open_recent",
    "palette.organize",
    "palette.placeholder",
    "palette.print",
    "palette.project_panel",
    "palette.redo",
    "palette.remove_view",
    "palette.save",
    "palette.save_as",
    "palette.select_all",
    "palette.settings",
    "palette.show_frame_meter",
    "palette.show_whole_diagram",
    "palette.template",
    "palette.theme_mode",
    "palette.theme_to_dark",
    "palette.theme_to_light",
    "palette.tool_rail",
    "palette.undo",
    "palette.view",
    "paper.align.center",
    "paper.align.end",
    "paper.align.justify",
    "paper.align.label",
    "paper.align.start",
    "paper.block.area",
    "paper.block.choose_diagram",
    "paper.block.copy_ddl",
    "paper.block.crop",
    "paper.block.crop_area",
    "paper.block.crop_reset",
    "paper.block.crop_whole",
    "paper.block.dialect",
    "paper.block.height_short",
    "paper.block.open_model",
    "paper.block.origin_removed",
    "paper.block.remove",
    "paper.block.state",
    "paper.block.width_short",
    "paper.comments.reply_on",
    "paper.comments.resolved",
    "paper.comments.title",
    "paper.export.generate_pdf",
    "paper.export.html",
    "paper.export.label",
    "paper.export.markdown",
    "paper.export.pdf",
    "paper.insert.group_page",
    "paper.insert.group_project",
    "paper.insert.group_text",
    "paper.insert.label",
    "paper.insert.search_project",
    "paper.kind",
    "paper.laying_out",
    "paper.layout_failed",
    "paper.link.back",
    "paper.link.broken_title",
    "paper.link.none",
    "paper.link.remove",
    "paper.link.retarget",
    "paper.link.search",
    "paper.mark.bold",
    "paper.mark.color",
    "paper.mark.highlight",
    "paper.mark.italic",
    "paper.mark.underline",
    "paper.no_aesthetic",
    "paper.page_of",
    "paper.pdf.failed",
    "paper.props.aesthetic",
    "paper.props.align",
    "paper.props.caption",
    "paper.props.code",
    "paper.props.contents",
    "paper.props.cover",
    "paper.props.cover_dark",
    "paper.props.cover_light",
    "paper.props.date",
    "paper.props.diagram_n",
    "paper.props.diagrams",
    "paper.props.document",
    "paper.props.highlight",
    "paper.props.images",
    "paper.props.labels",
    "paper.props.link",
    "paper.props.linked",
    "paper.props.logo",
    "paper.props.logo_pick",
    "paper.props.logo_remove",
    "paper.props.name",
    "paper.props.open_diagram",
    "paper.props.pages",
    "paper.props.size",
    "paper.props.source",
    "paper.props.status",
    "paper.props.tables",
    "paper.props.template",
    "paper.props.unlink",
    "paper.props.unlinked",
    "paper.props.version",
    "paper.props.width",
    "paper.saved",
    "paper.style.bullets",
    "paper.style.label",
    "paper.style.numbers",
    "paper.unsaved",
    "paper.untitled",
    "paper.words.one",
    "paper.words.other",
    "paper.zoom",
    "phone.align",
    "phone.all_kinds",
    "phone.arrows",
    "phone.arrows_both",
    "phone.arrows_end",
    "phone.arrows_none",
    "phone.arrows_start",
    "phone.back",
    "phone.cancel",
    "phone.close",
    "phone.copy_of",
    "phone.credits",
    "phone.dash_dashed",
    "phone.dash_dotted",
    "phone.dash_solid",
    "phone.decimal_mark",
    "phone.delete",
    "phone.delete_detail",
    "phone.delete_failed",
    "phone.diagrams",
    "phone.document",
    "phone.done",
    "phone.duplicate",
    "phone.edit_text",
    "phone.edited_days",
    "phone.edited_hours",
    "phone.edited_minutes",
    "phone.edited_now",
    "phone.edited_on",
    "phone.edited_on_year",
    "phone.edited_yesterday",
    "phone.empty_detail",
    "phone.empty_title",
    "phone.export_pdf",
    "phone.files",
    "phone.h",
    "phone.in_this_browser",
    "phone.in_this_browser_count",
    "phone.kind_architecture",
    "phone.kind_bpmn",
    "phone.kind_c4",
    "phone.kind_flowchart",
    "phone.kind_mind_map",
    "phone.kind_org_chart",
    "phone.kind_sequence",
    "phone.kind_state_machine",
    "phone.kind_states",
    "phone.kind_whiteboard",
    "phone.language_system",
    "phone.laying_out",
    "phone.line",
    "phone.line_color",
    "phone.link",
    "phone.link_to",
    "phone.lock",
    "phone.more",
    "phone.new",
    "phone.no_results",
    "phone.open_failed",
    "phone.open_failed_name",
    "phone.open_file",
    "phone.open_unreadable",
    "phone.place_and_size",
    "phone.present",
    "phone.presentation",
    "phone.props_height",
    "phone.redo",
    "phone.rename",
    "phone.save_failed",
    "phone.search",
    "phone.search_clear",
    "phone.select_more",
    "phone.settings",
    "phone.shape",
    "phone.share",
    "phone.share_failed",
    "phone.sort_name",
    "phone.sort_recent",
    "phone.source_code",
    "phone.storage",
    "phone.storage_low",
    "phone.storage_low_title",
    "phone.storage_used",
    "phone.text",
    "phone.text_size",
    "phone.theme",
    "phone.to_back",
    "phone.to_front",
    "phone.undo",
    "phone.unlock",
    "phone.version",
    "phone.w",
    "phone.writing",
    "phone.x",
    "phone.y",
    "settings.a11y.contrast",
    "settings.a11y.focus_ring",
    "settings.a11y.group_colors",
    "settings.a11y.group_motion",
    "settings.a11y.group_size",
    "settings.a11y.motion",
    "settings.a11y.motion_always",
    "settings.a11y.motion_follow",
    "settings.a11y.motion_never",
    "settings.a11y.thick_lines",
    "settings.a11y.vision",
    "settings.a11y.vision_deuteranopia",
    "settings.a11y.vision_protanopia",
    "settings.a11y.vision_standard",
    "settings.a11y.vision_tritanopia",
    "settings.accent",
    "settings.author",
    "settings.authoring",
    "settings.autosave",
    "settings.autosave_every",
    "settings.background",
    "settings.canvas",
    "settings.close",
    "settings.close_key",
    "settings.credits.fonts",
    "settings.credits.icons",
    "settings.credits.libraries",
    "settings.diagnostics",
    "settings.every_minutes.one",
    "settings.every_minutes.other",
    "settings.every_seconds.one",
    "settings.every_seconds.other",
    "settings.export.embed",
    "settings.export.file",
    "settings.export.format",
    "settings.export.image",
    "settings.export.scale",
    "settings.export.transparent",
    "settings.family",
    "settings.floating_tools",
    "settings.frame_meter",
    "settings.interface",
    "settings.keys.none",
    "settings.keys.read_only",
    "settings.keys.search",
    "settings.keys.sql_panel",
    "settings.keys.zoom_in",
    "settings.keys.zoom_out",
    "settings.language",
    "settings.language_none",
    "settings.language_search",
    "settings.language_system",
    "settings.minimap",
    "settings.mode",
    "settings.new_projects",
    "settings.page.about",
    "settings.page.accessibility",
    "settings.page.appearance",
    "settings.page.credits",
    "settings.page.editing",
    "settings.page.export",
    "settings.page.files",
    "settings.page.language",
    "settings.page.presentations",
    "settings.page.shortcuts",
    "settings.pins",
    "settings.presenter.camera",
    "settings.presenter.open_on",
    "settings.presenter.same_screen",
    "settings.presenter.second_screen",
    "settings.presenter.smooth",
    "settings.presenter.title",
    "settings.rail",
    "settings.recovery",
    "settings.snap",
    "settings.sql_dialect",
    "settings.themes_dark",
    "settings.themes_light",
    "settings.title",
    "settings.web_save",
    "shell.add_picture",
    "shell.backup_ago",
    "shell.backup_now",
    "shell.cancel",
    "shell.chip.activity",
    "shell.chip.bpmn",
    "shell.chip.c4",
    "shell.chip.class",
    "shell.chip.conceptual",
    "shell.chip.dfd",
    "shell.chip.document",
    "shell.chip.event_storming",
    "shell.chip.excalidraw",
    "shell.chip.flowchart",
    "shell.chip.free",
    "shell.chip.logical",
    "shell.chip.mind_map",
    "shell.chip.network",
    "shell.chip.org_chart",
    "shell.chip.paper",
    "shell.chip.presentation",
    "shell.chip.sequence",
    "shell.chip.state",
    "shell.chip.system_design",
    "shell.chip.tree",
    "shell.chip.use_case",
    "shell.chip.wbs",
    "shell.chip.wireframe",
    "shell.close",
    "shell.commands",
    "shell.dismiss",
    "shell.fit_tip",
    "shell.generate_sql",
    "shell.home_tab",
    "shell.items.diagrams",
    "shell.items.documents",
    "shell.items.new_document",
    "shell.items.new_presentation",
    "shell.items.presentations",
    "shell.new_tab_tip",
    "shell.organize",
    "shell.project.add",
    "shell.project.duplicate",
    "shell.project.more",
    "shell.project.pin",
    "shell.project.rename",
    "shell.project.tip",
    "shell.project.title",
    "shell.project.unpin",
    "shell.remove",
    "shell.settings_tip",
    "shell.snap_off",
    "shell.snap_off_tip",
    "shell.snap_on",
    "shell.snap_on_tip",
    "shell.tools_add",
    "shell.tools_collapse",
    "shell.tools_connect",
    "shell.tools_diagram",
    "shell.tools_elements",
    "shell.tools_expand",
    "shell.tools_navigate",
    "side.add_layer",
    "side.author_placeholder",
    "side.check",
    "side.comment_placeholder",
    "side.comments",
    "side.delete_layer",
    "side.delete_layer_confirm",
    "side.delete_layer_detail",
    "side.delete_layer_title",
    "side.hide_panel",
    "side.icons",
    "side.icons_all",
    "side.icons_brands",
    "side.icons_general",
    "side.icons_none",
    "side.icons_pick_for",
    "side.icons_project",
    "side.icons_recent",
    "side.layer_down",
    "side.layer_lock",
    "side.layer_up",
    "side.layer_visible",
    "side.layers",
    "side.library",
    "side.library_delete",
    "side.library_delete_confirm",
    "side.library_delete_detail",
    "side.library_delete_title",
    "side.library_rename",
    "side.library_save",
    "side.move_here_n.one",
    "side.move_here_n.other",
    "side.properties",
    "side.show_panel",
    "side.sql",
    "side.text",
    "slides.count.one",
    "slides.count.other",
    "slides.kind",
    "slides.minutes",
    "slides.notes",
    "slides.notes_of",
    "slides.present.here",
    "slides.present.label",
    "slides.present.start",
    "slides.presenter.next",
    "slides.slides",
    "slides.transition.cut",
    "slides.untitled",
    "slides.slide_selected",
    "slides.add",
    "slides.bad_duration",
    "slides.diagram",
    "slides.duplicate",
    "slides.duration",
    "slides.layout.label",
    "slides.new_layout",
    "slides.origin",
    "slides.present.presenter",
    "slides.presenter.back",
    "slides.presenter.blank",
    "slides.presenter.elapsed",
    "slides.presenter.end",
    "slides.presenter.forward",
    "slides.presenter.larger",
    "slides.presenter.last",
    "slides.presenter.left",
    "slides.presenter.no_audience",
    "slides.presenter.now",
    "slides.presenter.of_now",
    "slides.presenter.smaller",
    "slides.presenter.space",
    "slides.presenter.title",
    "slides.presenter_notes",
    "slides.remove",
    "slides.slide_n",
    "slides.tab.notes",
    "slides.tab.slide",
    "slides.tab.transition",
    "slides.text",
    "slides.title",
    "paper.missing_diagram",
    "slides.crop.area",
    "slides.crop.label",
    "slides.crop.whole",
    "slides.link",
    "slides.linked",
    "slides.no_layers",
    "slides.presenter.laser",
    "slides.reveal.all",
    "slides.reveal.by_layer",
    "slides.reveal.label",
    "slides.reveal.mode",
    "slides.transition.label",
    "sql_panel.changed_since",
    "sql_panel.copy_script",
    "sql_panel.full_script",
    "sql_panel.logical_only_hint",
    "sql_panel.mark_version",
    "sql_panel.save_prisma",
    "sql_panel.save_sql",
    "sql_panel.script_copied",
    "start.all_kinds",
    "start.all_templates",
    "start.category.architecture",
    "start.category.data",
    "start.category.free",
    "start.category.planning",
    "start.category.process",
    "start.category.screens",
    "start.category.structure",
    "start.category.uml",
    "start.documents",
    "start.examples",
    "start.filter_all",
    "start.import",
    "start.mine",
    "start.mine_none",
    "start.mine_tip",
    "start.no_recent",
    "start.no_results",
    "start.recent",
    "start.remove_template",
    "start.remove_template_detail",
    "start.remove_template_title",
    "start.search.all",
    "start.search.examples",
    "start.search.mine",
    "start.search.recent",
    "start.see_all",
    "start.see_n",
    "start.settings",
    "start.show_all_kinds",
    "start.template_save_failed",
    "start.template_saved",
    "start.title",
    "text_panel.apply",
    "text_panel.reload",
    "themes.mode.dark",
    "themes.mode.light",
    "themes.mode.system",
    "tools.appearance",
    "tools.label.link",
    "tools.label.select",
    "workspace.cancel",
    "workspace.export_failed",
    "workspace.imported",
    "workspace.imported_with_warnings.one",
    "workspace.imported_with_warnings.other",
    "workspace.new_from_template",
    "workspace.picture_unreadable",
    "workspace.space_default_name",
    "workspace.space_name_label",
    "workspace.space_name_placeholder",
    "workspace.space_rename_ok",
    "workspace.space_rename_title",
];

/// What the list of files shows of a stored file, and what opening it shows first.
#[derive(Serialize, Debug, PartialEq)]
pub struct Summary {
    /// The name the file goes by, as the phone app's list names it.
    pub title: String,
    /// `paper` for a document, `presentation` for slides, otherwise the diagram kind as the file names it.
    pub kind: String,
    /// The model, document or presentation shown when the file is opened.
    pub item: String,
}

/// A language the interface can be shown in.
#[derive(Serialize, Debug)]
pub struct Language {
    pub code: &'static str,
    /// Its name in its own words, as the phone app lists it.
    pub name: &'static str,
}

pub(crate) fn kind_id(kind: DiagramKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub(crate) fn kind_named(kind: &str) -> Result<DiagramKind, String> {
    serde_json::from_value(serde_json::Value::String(kind.to_string()))
        .map_err(|error| error.to_string())
}

fn read(text: &str) -> Result<Document, String> {
    let project = format::read(text).map_err(|error| error.to_string())?;
    Ok(Document::from_project(0, project))
}

fn write(project: &Project) -> Result<String, String> {
    format::write(project).map_err(|error| error.to_string())
}

/// The name, the kind and the first item of the `.cardinal` text `text`.
pub fn summary_of(text: &str) -> Result<Summary, String> {
    let doc = read(text)?;
    let project = doc.project_ref();
    let (kind, item) = if let Some(paper) = doc.paper() {
        ("paper".to_string(), paper.id.0.clone())
    } else if let Some(presentation) = doc.presentation() {
        ("presentation".to_string(), presentation.id.0.clone())
    } else {
        let first = project.models.first().map(|model| model.id.0.clone());
        (kind_id(doc.diagram.kind), first.unwrap_or_default())
    };
    Ok(Summary {
        title: doc.title(),
        kind,
        item,
    })
}

/// A new file with one empty diagram of `kind` (as the file names kinds) called `name`.
pub fn blank_diagram_text(kind: &str, name: &str) -> Result<String, String> {
    let mut doc = Document::blank(0, kind_named(kind)?, 1);
    doc.rename(name.to_string());
    write(&doc.project())
}

/// A new file with one document from the blank template, called `name`.
pub fn blank_paper_text(name: &str) -> Result<String, String> {
    let template = cardinal_paper::labels::find_template(cardinal_paper::labels::BLANK_TEMPLATE)
        .ok_or_else(|| cardinal_paper::labels::BLANK_TEMPLATE.to_string())?;
    let mut project = Project::new(name);
    project
        .papers
        .push(template.paper(ModelId("m1".into()), name));
    write(&project)
}

/// A new file with a presentation of one title slide, called `name`.
pub fn blank_presentation_text(name: &str) -> Result<String, String> {
    let mut presentation = Presentation::new(ModelId("m1".into()), name);
    presentation::edit::add_slide(&mut presentation, 0, SlideLayout::Title);
    let mut project = Project::new(name);
    project.presentations.push(presentation);
    write(&project)
}

/// The `.cardinal` text `text` with the name the list shows changed to `name`.
pub fn renamed_text(text: &str, name: &str) -> Result<String, String> {
    let mut doc = read(text)?;
    doc.rename(name.to_string());
    write(&doc.project())
}

/// `name`, or `name` with the first number after it that none of `taken` has, as the phone app names new files.
pub fn free_name_among(name: &str, taken: &[String]) -> String {
    cardinal_core::codec::unique_name(name, " ", |candidate| {
        taken.iter().any(|title| title == candidate)
    })
}

/// The catalog words of [`KEYS`] in the active language.
pub fn strings_now() -> HashMap<&'static str, &'static str> {
    KEYS.iter()
        .map(|key| (*key, cardinal_i18n::get(key)))
        .collect()
}

pub(crate) fn date_label(today: Date) -> String {
    format!("{:02}.{:02}.{}", today.day, today.month, today.year)
}

/// The Typst markup of presentation `id` of `project`, one slide a page, on a dark sheet when `dark`.
pub(crate) fn slides_markup(
    project: &Project,
    id: &str,
    dark: bool,
    today: Date,
) -> Result<cardinal_paper::Markup, String> {
    let presentation = project
        .presentation(&ModelId(id.to_string()))
        .ok_or_else(|| id.to_string())?;
    let aesthetic = cardinal_paper::labels::aesthetic_named(&presentation.props.aesthetic)
        .ok_or_else(|| cardinal_i18n::get("paper.no_aesthetic").to_string())?;
    let aesthetic = if dark {
        aesthetic.on_dark(DARK_SLIDE)
    } else {
        aesthetic
    };
    let labels = cardinal_paper::labels::labels_of_kind(String::new(), Status::Draft);
    let svg = |model: &ModelId, crop: &DiagramCrop| -> Option<Vec<u8>> {
        let diagram: &Diagram = &project.model(model)?.diagram;
        let area = match crop {
            DiagramCrop::Whole => None,
            DiagramCrop::Area(area) => Some(*area),
        };
        Some(cardinal_scene::svg::svg(diagram, palette(dark), None, "", "", area).into_bytes())
    };
    Ok(cardinal_paper::slides_typst(
        presentation,
        project,
        &aesthetic,
        &labels,
        &date_label(today),
        &svg,
        &svg,
    ))
}

impl Library {
    /// The presentations of the project, as `{id, name, kind}` entries of kind `presentation`.
    pub fn presentations(&self) -> Vec<super::Entry> {
        self.project
            .presentations
            .iter()
            .map(|presentation| super::Entry {
                id: presentation.id.0.clone(),
                name: presentation.name.clone(),
                kind: "presentation".to_string(),
            })
            .collect()
    }

    /// The Typst markup of presentation `id`, one slide a page, on a dark sheet when `dark`.
    fn slides_markup(
        &self,
        id: &str,
        dark: bool,
        today: Date,
    ) -> Result<cardinal_paper::Markup, String> {
        slides_markup(&self.project, id, dark, today)
    }

    /// Lays out presentation `id` one slide a page, on a dark sheet when `dark`, and returns its slide count. The
    /// slides are then read as pages.
    pub fn present(&mut self, id: &str, dark: bool, today: Date) -> Result<usize, String> {
        let markup = self.slides_markup(id, dark, today)?;
        let pages = cardinal_paper::compile(&markup, today).map_err(|error| error.to_string())?;
        let count = pages.len();
        self.pages = Some(pages);
        Ok(count)
    }

    /// How many words document `paper` holds, as the desktop's status bar counts them.
    pub fn words(&self, paper: &str) -> Option<usize> {
        let document = self.project.paper(&ModelId(paper.to_string()))?;
        Some(document.word_count())
    }

    /// The speaker notes of each slide of presentation `id`, in showing order.
    pub fn notes(&self, id: &str) -> Option<Vec<String>> {
        let presentation = self.project.presentation(&ModelId(id.to_string()))?;
        Some(
            presentation
                .slides
                .iter()
                .map(|slide| slide.notes.clone())
                .collect(),
        )
    }

    /// How long presentation `id` runs, in minutes rounded up.
    pub fn minutes(&self, id: &str) -> Option<u32> {
        let presentation = self.project.presentation(&ModelId(id.to_string()))?;
        Some(cardinal_core::presentation::navigate::total_seconds(presentation).div_ceil(60))
    }

    /// Document `paper` written as Markdown (`md`) or as an HTML page (`html`), as the desktop exports it.
    pub fn export_paper(&self, paper: &str, format: &str) -> Result<Vec<u8>, String> {
        let document = self
            .project
            .paper(&ModelId(paper.to_string()))
            .ok_or_else(|| paper.to_string())?;
        let project = &self.project;
        let labels = cardinal_paper::labels::labels(document);
        match format {
            "md" => {
                let text = cardinal_paper::to_markdown(document, project, &labels);
                Ok((text.lines.join("\n") + "\n").into_bytes())
            }
            "html" => {
                let aesthetic = cardinal_paper::labels::aesthetic_of(document)
                    .ok_or_else(|| cardinal_i18n::get("paper.no_aesthetic").to_string())?;
                let svg = |model: &ModelId, crop: &DiagramCrop| -> Option<Vec<u8>> {
                    let diagram = &project.model(model)?.diagram;
                    let area = match crop {
                        DiagramCrop::Whole => None,
                        DiagramCrop::Area(area) => Some(*area),
                    };
                    Some(
                        cardinal_scene::svg::svg(diagram, palette(false), None, "", "", area)
                            .into_bytes(),
                    )
                };
                Ok(
                    cardinal_paper::to_html(document, project, &aesthetic, &labels, &svg)
                        .into_bytes(),
                )
            }
            other => Err(other.to_string()),
        }
    }

    /// Presentation `id` as a PDF, one slide a page, on light slides as it prints.
    pub fn slides_pdf(&self, id: &str, today: Date) -> Result<Vec<u8>, String> {
        let markup = self.slides_markup(id, false, today)?;
        cardinal_paper::pdf(&markup, today).map_err(|error| error.to_string())
    }

    /// Document `paper` as a PDF, on light paper as it prints.
    pub fn pdf(&self, paper: &str, today: Date) -> Result<Vec<u8>, String> {
        let document = self
            .project
            .paper(&ModelId(paper.to_string()))
            .ok_or_else(|| paper.to_string())?;
        let project = &self.project;
        let svg = |model: &ModelId, crop: &DiagramCrop| -> Option<Vec<u8>> {
            let diagram = &project.model(model)?.diagram;
            let area = match crop {
                DiagramCrop::Whole => None,
                DiagramCrop::Area(area) => Some(*area),
            };
            Some(cardinal_scene::svg::svg(diagram, palette(false), None, "", "", area).into_bytes())
        };
        let markup = cardinal_paper::labels::markup_with(document, project, None, &svg)
            .ok_or_else(|| document.name.clone())?;
        cardinal_paper::pdf(&markup, today).map_err(|error| error.to_string())
    }
}

#[wasm_bindgen]
impl Reader {
    /// JSON array of `{id, name, kind}` of the project's presentations.
    pub fn presentations(&self) -> Result<String, JsError> {
        json(&self.0.presentations())
    }

    /// Lays out presentation `id` for the date given, and returns its slide count; the slides are read as pages.
    pub fn present(
        &mut self,
        id: &str,
        dark: bool,
        year: i32,
        month: u8,
        day: u8,
    ) -> Result<usize, JsError> {
        self.0
            .present(id, dark, Date { year, month, day })
            .map_err(|error| JsError::new(&error))
    }

    /// How many words document `paper` holds; 0 when the file has no such document.
    pub fn words(&self, paper: &str) -> usize {
        self.0.words(paper).unwrap_or_default()
    }

    /// JSON array of the speaker notes of each slide of presentation `id`; empty when the file has no such
    /// presentation.
    pub fn notes(&self, id: &str) -> Result<String, JsError> {
        json(&self.0.notes(id).unwrap_or_default())
    }

    /// How long presentation `id` runs, in minutes rounded up; 0 when the file has no such presentation.
    pub fn minutes(&self, id: &str) -> u32 {
        self.0.minutes(id).unwrap_or_default()
    }

    /// The bytes of document `paper` written as Markdown (`md`) or as an HTML page (`html`).
    pub fn export_paper(&self, paper: &str, format: &str) -> Result<Vec<u8>, JsError> {
        self.0
            .export_paper(paper, format)
            .map_err(|error| JsError::new(&error))
    }

    /// The bytes of presentation `id` as a PDF, for the date given.
    pub fn slides_pdf(&self, id: &str, year: i32, month: u8, day: u8) -> Result<Vec<u8>, JsError> {
        self.0
            .slides_pdf(id, Date { year, month, day })
            .map_err(|error| JsError::new(&error))
    }

    /// The bytes of document `paper` as a PDF, for the date given.
    pub fn pdf(&self, paper: &str, year: i32, month: u8, day: u8) -> Result<Vec<u8>, JsError> {
        self.0
            .pdf(paper, Date { year, month, day })
            .map_err(|error| JsError::new(&error))
    }
}

fn js<T>(result: Result<T, String>) -> Result<T, JsError> {
    result.map_err(|error| JsError::new(&error))
}

/// JSON `{title, kind, item}` of the `.cardinal` text `text`.
#[wasm_bindgen]
pub fn summary(text: &str) -> Result<String, JsError> {
    json(&js(summary_of(text))?)
}

/// The `.cardinal` text of a new file with one empty diagram of `kind` called `name`.
#[wasm_bindgen]
pub fn blank_diagram(kind: &str, name: &str) -> Result<String, JsError> {
    js(blank_diagram_text(kind, name))
}

/// The `.cardinal` text of a new file with one blank document called `name`.
#[wasm_bindgen]
pub fn blank_paper(name: &str) -> Result<String, JsError> {
    js(blank_paper_text(name))
}

/// The `.cardinal` text of a new file with a presentation of one title slide called `name`.
#[wasm_bindgen]
pub fn blank_presentation(name: &str) -> Result<String, JsError> {
    js(blank_presentation_text(name))
}

/// The `.cardinal` text `text` renamed to `name`.
#[wasm_bindgen]
pub fn renamed(text: &str, name: &str) -> Result<String, JsError> {
    js(renamed_text(text, name))
}

/// `name`, or `name` numbered so that it is none of the JSON array of names `taken`.
#[wasm_bindgen]
pub fn free_name(name: &str, taken: &str) -> Result<String, JsError> {
    let taken: Vec<String> =
        serde_json::from_str(taken).map_err(|error| JsError::new(&error.to_string()))?;
    Ok(free_name_among(name, &taken))
}

/// `text` without case or accents, for searching.
#[wasm_bindgen]
pub fn fold(text: &str) -> String {
    cardinal_core::text::fold(text)
}

/// JSON object of the interface's words in the active language, by catalog key.
#[wasm_bindgen]
pub fn strings() -> Result<String, JsError> {
    json(&strings_now())
}

/// JSON array of `{code, name}` of the languages the interface can be shown in.
#[wasm_bindgen]
pub fn languages() -> Result<String, JsError> {
    let languages: Vec<Language> = cardinal_i18n::languages()
        .iter()
        .map(|code| Language {
            code,
            name: cardinal_i18n::language_name(code),
        })
        .collect();
    json(&languages)
}

/// The version of the app, as its settings show it: the one CI stamps on releases, else the workspace's.
#[wasm_bindgen]
pub fn version() -> String {
    option_env!("CARDINAL_VERSION")
        .unwrap_or(env!("CARGO_PKG_VERSION"))
        .to_string()
}

/// The address of the app's source code.
#[wasm_bindgen]
pub fn repository() -> String {
    env!("CARGO_PKG_REPOSITORY").to_string()
}

/// The language code the interface uses for the browser's locale `locale`, such as `pt-BR` for `pt`.
#[wasm_bindgen]
pub fn resolve_language(locale: &str) -> String {
    cardinal_i18n::resolve(locale).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_diagram_is_named_as_asked_and_reads_back_as_its_kind() {
        let text = blank_diagram_text("flowchart", "Fluxograma 2").unwrap();
        let summary = summary_of(&text).unwrap();
        assert_eq!(summary.title, "Fluxograma 2");
        assert_eq!(summary.kind, "flowchart");
        assert!(!summary.item.is_empty());
        assert!(blank_diagram_text("no_such_kind", "x").is_err());
    }

    #[test]
    fn a_new_document_and_a_new_presentation_say_what_they_are() {
        let paper = summary_of(&blank_paper_text("Relatório").unwrap()).unwrap();
        assert_eq!(
            (paper.title.as_str(), paper.kind.as_str()),
            ("Relatório", "paper")
        );
        let slides = summary_of(&blank_presentation_text("Aula").unwrap()).unwrap();
        assert_eq!(
            (slides.title.as_str(), slides.kind.as_str()),
            ("Aula", "presentation")
        );
    }

    #[test]
    fn renaming_changes_the_name_the_list_shows() {
        let text = blank_presentation_text("Aula").unwrap();
        let renamed = renamed_text(&text, "Aula 1").unwrap();
        assert_eq!(summary_of(&renamed).unwrap().title, "Aula 1");
        let diagram = blank_diagram_text("mind_map", "Ideias").unwrap();
        let renamed = renamed_text(&diagram, "Plano").unwrap();
        assert_eq!(summary_of(&renamed).unwrap().title, "Plano");
    }

    #[test]
    fn new_names_count_up_from_two() {
        let taken = ["Fluxograma".to_string(), "Fluxograma 2".to_string()];
        assert_eq!(free_name_among("Fluxograma", &taken), "Fluxograma 3");
        assert_eq!(free_name_among("Estados", &taken), "Estados");
    }

    #[test]
    fn a_presentation_lays_out_one_page_per_slide_and_a_document_prints() {
        let text = blank_presentation_text("Aula").unwrap();
        let mut library = Library::open(text.as_bytes()).unwrap();
        let id = library.presentations()[0].id.clone();
        let today = Date {
            year: 2027,
            month: 1,
            day: 1,
        };
        assert_eq!(library.present(&id, true, today).unwrap(), 1);
        assert!(library.page(0).is_some_and(|svg| svg.contains("<svg")));
        assert!(library.slides_pdf(&id, today).unwrap().starts_with(b"%PDF"));
        let paper = Library::open(blank_paper_text("Nota").unwrap().as_bytes()).unwrap();
        let id = paper.entries()[0].id.clone();
        assert!(paper.pdf(&id, today).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn the_status_bar_counts_a_documents_words_and_a_presentations_minutes() {
        let paper = Library::open(blank_paper_text("Nota").unwrap().as_bytes()).unwrap();
        let id = paper.entries()[0].id.clone();
        assert_eq!(paper.words(&id), Some(0));
        assert_eq!(paper.words("missing"), None);
        let mut presentation = Presentation::new(ModelId("m1".into()), "Aula");
        presentation::edit::add_slide(&mut presentation, 0, SlideLayout::Title);
        presentation::edit::add_slide(&mut presentation, 1, SlideLayout::Title);
        let slides: Vec<_> = presentation.slides.iter().map(|slide| slide.id).collect();
        presentation::edit::set_duration(&mut presentation, slides[0], 90);
        presentation::edit::set_duration(&mut presentation, slides[1], 45);
        let mut project = Project::new("Aula");
        project.presentations.push(presentation);
        let slides = Library::open(write(&project).unwrap().as_bytes()).unwrap();
        assert_eq!(slides.minutes("m1"), Some(3));
        assert_eq!(slides.minutes("missing"), None);
    }

    #[test]
    fn a_presentation_gives_the_notes_of_each_slide_in_order() {
        let mut presentation = Presentation::new(ModelId("m1".into()), "Aula");
        presentation::edit::add_slide(&mut presentation, 0, SlideLayout::Title);
        presentation::edit::add_slide(&mut presentation, 1, SlideLayout::Title);
        let second = presentation.slides[1].id;
        presentation::edit::set_notes(&mut presentation, second, "Falar do índice");
        let mut project = Project::new("Aula");
        project.presentations.push(presentation);
        let library = Library::open(write(&project).unwrap().as_bytes()).unwrap();
        assert_eq!(
            library.notes("m1"),
            Some(vec![String::new(), "Falar do índice".to_string()])
        );
        assert_eq!(library.notes("missing"), None);
    }

    #[test]
    fn a_document_exports_as_markdown_and_html_but_not_as_an_unknown_format() {
        let mut project = Project::new("Nota");
        let id = project.add_paper("Nota");
        let paper = project.paper_mut(&id).unwrap();
        paper.push(cardinal_core::paper::BlockKind::Heading {
            level: 1,
            text: cardinal_core::RichText::new("Matrícula"),
        });
        let library = Library::open(write(&project).unwrap().as_bytes()).unwrap();
        let markdown = String::from_utf8(library.export_paper(&id.0, "md").unwrap()).unwrap();
        assert!(markdown.contains("# Matrícula"));
        let html = String::from_utf8(library.export_paper(&id.0, "html").unwrap()).unwrap();
        assert!(html.contains("Matrícula") && html.contains("<h1"));
        assert!(library.export_paper(&id.0, "odt").is_err());
        assert!(library.export_paper("missing", "md").is_err());
    }

    #[test]
    fn every_word_the_web_app_shows_is_in_the_catalog() {
        let missing: Vec<&str> = KEYS
            .iter()
            .copied()
            .filter(|key| !cardinal_i18n::has(key))
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
