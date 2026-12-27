//! The command vocabulary shared by the palette, menus and shortcuts, and its dispatcher.
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{Context, Window};

use crate::panels::side::Side;
use crate::tools::Tool;
use crate::workspace::Workspace;

#[derive(Clone, PartialEq)]
/// One user-invocable action.
/// Commands carry their parameters (a diagram kind, a path, a position) so the same value can be listed in the palette and run later.
pub enum Cmd {
    New(DiagramKind),
    /// Opens a copy of a ready-made template.
    Template(crate::templates::Template),
    /// Opens the gallery of kinds and templates.
    Gallery,
    /// Saves the active diagram among the user's templates.
    SaveTemplate,
    /// Asks for image files and places them in the diagram.
    InsertPicture,
    Open,
    OpenRecent(std::path::PathBuf),
    /// Asks for files of one format, named as in the open dialog's filters (`draw.io`, `Astah`...).
    OpenFormat(String),
    /// Shows a file in the system file manager.
    RevealFile(std::path::PathBuf),
    /// Puts a file's full path on the clipboard.
    CopyPath(std::path::PathBuf),
    /// Drops a file from the recent list without touching it.
    ForgetRecent(std::path::PathBuf),
    Save,
    SaveAs,
    Close,
    /// Closes every project but the active one, asking about each with unsaved changes.
    CloseOthers,
    /// Closes every project, asking about each with unsaved changes.
    CloseAll,
    /// Closes the projects after the active one, asking about each with unsaved changes.
    CloseRight,
    Undo,
    Redo,
    Primary,
    SideMermaid,
    ExportPng,
    ExportSvg,
    ExportPdf,
    /// Saves a copy of the document as a draw.io file.
    ExportDrawio,
    /// Saves a copy of the active model as a Visio drawing with editable shapes.
    ExportVisio,
    /// Saves a copy of the active model as a PowerPoint slide with editable shapes.
    ExportPowerPoint,
    /// Copies the selection as draw.io XML, ready to paste into draw.io.
    CopyDrawio,
    /// Saves a copy of the active model as an Excalidraw scene.
    ExportExcalidraw,
    /// Copies the selection as Excalidraw clipboard JSON, ready to paste into Excalidraw.
    CopyExcalidraw,
    /// Copies the selection, or the whole diagram, to the clipboard as an image.
    CopyImage,
    /// Copies the selection, or the whole diagram, to the clipboard as SVG code.
    CopySvg,
    /// Puts the outline of the active diagram on the clipboard as Markdown.
    CopyDescription,
    /// Turns the selected shapes by this many degrees clockwise, or straightens them with `None`.
    Rotate(Option<i16>),
    /// Opens the find bar, with the replace row when set.
    Find(bool),
    Normalize,
    Print,
    Fit,
    Theme,
    About,
    Settings,
    Language(&'static str),
    Palette,
    InsertAt(Tool, f32, f32),
    /// Adds what the insert menu names at window position `(x, y)`.
    Insert(crate::canvas::insert::InsertKind, f32, f32),
    Rename,
    Properties,
    /// Opens the first list of the quick actions bar over the selection.
    QuickActions,
    Copy,
    Cut,
    Paste,
    /// Pastes the clipboard as plain text, without its styles.
    PastePlain,
    /// Tab in a document: changes the list level or moves to the next table cell, `true` going back; elsewhere it
    /// moves the focus.
    Indent(bool),
    Duplicate,
    /// Copies the look of an element: the one given, else the first selected.
    CopyStyle(Option<cardinal_core::ElementId>),
    PasteStyle,
    /// Gives the copied style to every element of the kind it was copied from.
    ApplyStyleToKind,
    Lock,
    Group,
    Ungroup,
    SaveToLibrary,
    /// Makes the selected shapes containers, or plain shapes again.
    Container(bool),
    /// Unlocks one element, or all of them when `None`.
    Unlock(Option<cardinal_core::ElementId>),
    Snap,
    Family(&'static str),
    Mode(crate::themes::Mode),
    Accent(&'static str),
    Background(crate::settings::Background),
    Minimap,
    /// Switches the active diagram between hand-drawn and precise strokes.
    Sketch,
    /// Compares the active model with an older version.
    Compare,
    /// Compares the active model with the newest earlier version of its file; not offered on the web build.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    VersionHistory,
    Pins,
    /// Switches the tools between the rail on the left and the floating bar at the bottom.
    FloatingTools,
    /// Shows or hides the names in the tool rail.
    ToolNames,
    /// Shows or hides the frame rate and memory in a corner of the window.
    FrameMeter,
    /// Switches how the tool rail shows the tools.
    Rail(crate::settings::RailMode),
    /// Runs the first-run setup again.
    Onboarding,
    Tool(Tool),
    SelectAll,
    Delete,
    Recover,
    AddModel(DiagramKind),
    /// Adds a blank paper to the project and opens it.
    AddPaper,
    /// Adds a presentation with one title slide to the project and opens it.
    AddPresentation,
    /// Puts a copy of the slide shown right after it.
    DuplicateSlide,
    /// Removes the slide shown.
    RemoveSlide,
    /// Shows the open presentation from its first slide, or with `false` from the slide shown.
    Present(bool),
    /// Shows the open presentation from its first slide with the presenter's view: notes, timer and what comes next.
    PresentWithNotes,
    SwitchModel(cardinal_core::project::ModelId),
    RemoveModel,
    Organize,
    Tidy,
    ExportText(crate::workspace::exports::TextExport),
    Import(crate::workspace::imports::ImportKind),
    /// Imports the `.prisma` files of a chosen folder as one schema; not offered on the web build.
    ImportPrismaFolder,
    ImportRepository,
    SuggestConceptual,
    Side(crate::panels::side::Side),
    Reveal(cardinal_core::ElementId),
    Connect,
    /// Starts a link from an element; the next click on another shape ends it.
    LinkFrom(cardinal_core::ElementId),
    /// Links an element to another part of the project, or removes its link.
    SetLink(
        cardinal_core::ElementId,
        Option<cardinal_core::refs::LinkTarget>,
    ),
    FollowLink(cardinal_core::ElementId),
    /// Lists where the active diagram, or one of its elements, is used.
    WhereUsed(Option<cardinal_core::ElementId>),
    ShowUse(cardinal_core::refs::Use),
    SidePanel,
    NewView,
    View(Option<String>),
    RemoveView,
    Arrange(cardinal_core::layout::guides::Arrange),
    ZoomIn,
    ZoomOut,
    /// Back to 100%.
    ZoomReset,
    /// Draws the whole interface one step larger, smaller, or back at the system's size (`None`).
    InterfaceZoom(Option<bool>),
    /// Moves this many tabs to the right, or left when negative.
    NextTab(i8),
    /// Opens the menu of the active project's diagrams and documents.
    ItemsMenu,
    /// Opens the project panel over the canvas, or closes it.
    ProjectPanel,
    /// Shows the start screen.
    Home,
    /// Starts renaming a diagram or document of the active project in the project panel.
    RenameItem(cardinal_core::project::ModelId),
    /// Adds a copy of a diagram or document of the active project.
    DuplicateItem(cardinal_core::project::ModelId),
    /// Asks to remove a diagram or document of the active project.
    RemoveItem(cardinal_core::project::ModelId),
    /// Closes whatever is open on top, or clears the selection.
    Cancel,
    /// Adds a sibling mind map topic, or renames the selection elsewhere.
    Enter,
    /// Adds a child mind map topic.
    Branch,
    Format(cardinal_core::Flag),
    /// Gives the text blocks of a document's selection a style.
    PaperStyle(crate::paper::text::PaperStyle),
    AppMenu,
    /// Shows a side panel, or hides it when it is already showing.
    ToggleSide(Side),
    Quit,
    /// Switches to the workspace at this position of the title bar menu.
    Space(usize),
    /// Asks for a name and creates a workspace.
    NewSpace,
    /// Asks for a new name for the current workspace.
    RenameSpace,
    /// Takes the current workspace off the list, after asking.
    RemoveSpace,
    /// Asks for a folder and opens it as a workspace.
    OpenSpaceFolder,
    /// Searches the elements of every project in the workspace.
    SearchSpace,
    /// Moves (or, when `copy`, copies) a project to the workspace at this position of the title bar menu.
    SendToSpace(std::path::PathBuf, usize, bool),
}

impl Workspace {
    /// Whether to list `cmd` in the menus and the palette: a document and a presentation hide the diagram, so the
    /// commands that would export it are left out over them.
    pub(crate) fn offers(&self, cmd: &Cmd) -> bool {
        let (paper, slides) = (self.paper_is_open(), self.slides_open());
        match cmd {
            Cmd::ExportPng
            | Cmd::ExportSvg
            | Cmd::ExportDrawio
            | Cmd::ExportVisio
            | Cmd::ExportExcalidraw
            | Cmd::ExportText(_)
            | Cmd::SaveTemplate
            | Cmd::CopySvg
            | Cmd::CopyDrawio
            | Cmd::CopyExcalidraw => !paper && !slides,
            Cmd::ExportPowerPoint => !paper,
            Cmd::CopyImage => !slides,
            Cmd::Copy
            | Cmd::Cut
            | Cmd::Paste
            | Cmd::PastePlain
            | Cmd::SelectAll
            | Cmd::Delete
            | Cmd::Duplicate
            | Cmd::Indent(_)
            | Cmd::Format(_)
            | Cmd::Rotate(_)
            | Cmd::Find(_)
            | Cmd::Normalize
            | Cmd::Rename
            | Cmd::InsertAt(..)
            | Cmd::Insert(..)
            | Cmd::Tool(_)
            | Cmd::CopyStyle(_)
            | Cmd::PasteStyle
            | Cmd::ApplyStyleToKind
            | Cmd::Lock
            | Cmd::Unlock(_)
            | Cmd::Group
            | Cmd::Ungroup
            | Cmd::Container(_)
            | Cmd::SaveToLibrary
            | Cmd::Arrange(_)
            | Cmd::Organize
            | Cmd::Tidy
            | Cmd::CopyDescription
            | Cmd::Branch => !paper && !slides,
            _ => true,
        }
    }

    /// Executes `cmd` against the workspace.
    /// Side-panel commands also unhide the side panel.
    pub fn run_cmd(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        if self.paper_text_cmd(&cmd, window, cx) {
            return;
        }
        match cmd {
            Cmd::New(kind) => self.new_doc(kind, cx),
            Cmd::Template(template) => self.new_from_template(template, cx),
            Cmd::Gallery => self.open_gallery(window, cx),
            Cmd::SaveTemplate => self.save_as_template(cx),
            Cmd::InsertPicture => self.pick_pictures(cx),
            Cmd::Open => self.open_dialog(cx),
            Cmd::AddModel(k) => self.add_model(k, cx),
            Cmd::AddPaper => self.add_paper(cx),
            Cmd::AddPresentation => self.add_presentation(cx),
            Cmd::DuplicateSlide => self.duplicate_slide(cx),
            Cmd::RemoveSlide => self.remove_slide(cx),
            Cmd::Present(from_start) => self.present(from_start, window, cx),
            Cmd::PresentWithNotes => self.present_with_notes(window, cx),
            Cmd::ExportPng | Cmd::ExportSvg | Cmd::ExportPdf | Cmd::Print
                if self.paper_is_open() =>
            {
                self.export_paper_pdf(window, cx)
            }
            Cmd::ExportPng | Cmd::ExportSvg | Cmd::ExportPdf | Cmd::Print if self.slides_open() => {
                self.export_slides(crate::slides::SlidesFormat::Pdf, cx)
            }
            Cmd::ExportPowerPoint if self.slides_open() => {
                self.export_slides(crate::slides::SlidesFormat::PowerPoint, cx)
            }
            _ if !self.offers(&cmd) => {}
            Cmd::SwitchModel(id) => self.switch_model(&id, cx),
            Cmd::RemoveModel => self.remove_active_model(window, cx),
            Cmd::OpenRecent(path) => self.open_path(&path, cx),
            Cmd::Space(index) => self.switch_space(index, window, cx),
            Cmd::NewSpace => self.open_space_name(false, window, cx),
            Cmd::RenameSpace => self.open_space_name(true, window, cx),
            Cmd::SearchSpace => self.open_space_search(window, cx),
            #[cfg(not(target_family = "wasm"))]
            Cmd::RemoveSpace => self.ask_remove_space(window, cx),
            #[cfg(not(target_family = "wasm"))]
            Cmd::OpenSpaceFolder => self.open_space_folder(window, cx),
            #[cfg(not(target_family = "wasm"))]
            Cmd::SendToSpace(path, index, copy) => self.send_to_space(&path, index, copy, cx),
            #[cfg(target_family = "wasm")]
            Cmd::RemoveSpace | Cmd::OpenSpaceFolder | Cmd::SendToSpace(..) => {}
            Cmd::OpenFormat(name) => self.open_format_dialog(&name, cx),
            Cmd::Save => {
                self.save(false, cx);
            }
            Cmd::SaveAs => {
                self.save(true, cx);
            }
            Cmd::Close => {
                if let Some(home) = self.home {
                    self.close_home(home, cx)
                } else if let Some(i) = self.active {
                    self.close_tab(i, window, cx)
                }
            }
            Cmd::CloseOthers => {
                let keep = self.doc().map(|doc| doc.id);
                self.close_tabs(|doc| Some(doc.id) != keep, window, cx)
            }
            Cmd::CloseAll => self.close_tabs(|_| true, window, cx),
            Cmd::CloseRight => {
                let keep = self.active.unwrap_or(0);
                let doomed: Vec<u64> = self.docs.iter().skip(keep + 1).map(|doc| doc.id).collect();
                self.close_tabs(|doc| doomed.contains(&doc.id), window, cx)
            }
            Cmd::Undo => self.undo(false, cx),
            Cmd::Redo => self.undo(true, cx),
            Cmd::Primary if self.review.is_some() => self.apply_review(cx),
            Cmd::Primary => self.primary_action(window, cx),
            Cmd::Side(side) => {
                self.side = side;
                self.settings.side_hidden = false;
            }
            Cmd::SideMermaid => {
                self.show_text_as(crate::panels::text_sync::TextLanguage::Mermaid);
            }
            Cmd::Reveal(id) => self.reveal(id, cx),
            Cmd::Connect => self.open_connect(window, cx),
            Cmd::LinkFrom(id) => self.link_from(id, cx),
            Cmd::SetLink(id, target) => self.set_link(id, target, cx),
            Cmd::FollowLink(id) => self.open_link(id, cx),
            Cmd::WhereUsed(element) => self.open_where_used(element, window, cx),
            Cmd::ShowUse(place) => self.show_use(place, cx),
            Cmd::SidePanel => self.toggle_side_panel(cx),
            Cmd::NewView => self.add_view_from_selection(cx),
            Cmd::View(id) => self.set_view(id, cx),
            Cmd::RemoveView => self.remove_active_view(window, cx),
            Cmd::ExportPng => self.open_export(true, window, cx),
            Cmd::ExportSvg => self.open_export(false, window, cx),
            Cmd::ExportPdf => self.export_pdf(cx),
            Cmd::ExportDrawio => self.export_drawio(cx),
            Cmd::ExportVisio => self.export_visio(cx),
            Cmd::ExportPowerPoint => self.export_powerpoint(cx),
            Cmd::CopyDrawio => self.copy_drawio(cx),
            Cmd::ExportExcalidraw => self.export_excalidraw(cx),
            Cmd::CopyExcalidraw => self.copy_excalidraw(cx),
            Cmd::CopyImage => self.copy_image(cx),
            Cmd::CopySvg => self.copy_svg(cx),
            Cmd::CopyDescription => self.copy_description(cx),
            Cmd::Rotate(by) => self.rotate_selection(by.map(f32::from), cx),
            Cmd::Find(replace) => {
                if replace {
                    self.open_replace(window, cx)
                } else {
                    self.open_find(window, cx)
                }
            }
            Cmd::Print => self.print(cx),
            Cmd::Normalize => {
                self.side = crate::panels::side::Side::Check;
                self.settings.side_hidden = false;
                self.load_table_fds(window, cx);
            }
            Cmd::Fit => self.zoom_fit(cx),
            Cmd::Organize => self.organize(cx),
            Cmd::ExportText(format) => self.export_text(format, cx),
            Cmd::Import(kind) => self.import_dialog(kind, cx),
            #[cfg(not(target_family = "wasm"))]
            Cmd::ImportPrismaFolder => self.import_prisma_folder_dialog(cx),
            #[cfg(not(target_family = "wasm"))]
            Cmd::ImportRepository => self.import_repository_dialog(cx),
            #[cfg(target_family = "wasm")]
            Cmd::ImportPrismaFolder | Cmd::ImportRepository => {}
            Cmd::SuggestConceptual => self.suggest_conceptual(cx),
            Cmd::Tidy => self.tidy(cx),
            Cmd::Arrange(arrange) => self.arrange(arrange, cx),
            Cmd::Theme => self.toggle_theme(window, cx),
            Cmd::About => self.open_about(window, cx),
            Cmd::RevealFile(path) => crate::io::reveal(&path),
            Cmd::CopyPath(path) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.display().to_string()));
                self.say(
                    crate::workspace::said!(tr!("workspace.path_copied")),
                    crate::workspace::Tone::Ok,
                );
                cx.notify();
            }
            Cmd::ForgetRecent(path) => {
                self.settings.recent.retain(|r| r.path != path);
                self.settings.save();
                cx.notify();
            }
            Cmd::Settings => self.open_settings(window, cx),
            Cmd::Language(code) => {
                crate::ui::set_language(code);
                self.settings.language = Some(code.to_string());
                self.settings.save();
                cx.notify();
            }
            Cmd::Palette if self.paper_link_wanted(cx) => self.open_paper_link(window, cx),
            Cmd::Palette => self.open_palette(window, cx),
            Cmd::InsertAt(tool, x, y) => self.insert_at(tool, x, y, window, cx),
            Cmd::Insert(entry, x, y) => self.insert_kind_at(entry, x, y, window, cx),
            Cmd::Rename => self.rename(window, cx),
            Cmd::Properties => {
                self.reveal_properties(cx);
            }
            Cmd::QuickActions => self.open_quick_actions(cx),
            Cmd::Copy => self.copy(false, cx),
            Cmd::Cut => self.copy(true, cx),
            Cmd::Paste | Cmd::PastePlain => self.paste(16.0, cx),
            Cmd::Indent(true) => window.focus_prev(cx),
            Cmd::Indent(false) => window.focus_next(cx),
            Cmd::Duplicate => self.duplicate(cx),
            Cmd::CopyStyle(from) => self.copy_style(from, cx),
            Cmd::PasteStyle => self.paste_style(cx),
            Cmd::ApplyStyleToKind => self.apply_style_to_kind(cx),
            Cmd::Lock => self.lock_selection(cx),
            Cmd::Group => self.group_selection(cx),
            Cmd::Ungroup => self.ungroup_selection(cx),
            Cmd::SaveToLibrary => self.save_to_library(cx),
            Cmd::Container(on) => self.set_container(on, cx),
            Cmd::Unlock(id) => self.unlock(id, cx),
            Cmd::Snap => self.toggle_snap(cx),
            Cmd::Family(id) => self.set_family(id, window, cx),
            Cmd::Mode(mode) => self.set_mode(mode, window, cx),
            Cmd::Accent(id) => self.set_accent(id, window, cx),
            Cmd::Minimap => self.toggle_minimap(cx),
            Cmd::Compare => self.open_compare(cx),
            Cmd::VersionHistory => self.open_version_history(cx),
            Cmd::Sketch => {
                let on = self.doc().is_some_and(|d| d.diagram.sketched());
                self.set_sketch((!on).then_some(1), cx);
            }
            Cmd::FloatingTools => self.toggle_floating_tools(cx),
            Cmd::ToolNames => self.toggle_tool_names(cx),
            Cmd::Rail(mode) => self.set_rail_mode(mode, cx),
            Cmd::Onboarding => self.restart_onboarding(window, cx),
            Cmd::Pins => {
                self.settings.hide_pins = !self.settings.hide_pins;
                self.settings.save();
                cx.notify();
            }
            Cmd::FrameMeter => {
                self.settings.frame_meter = !self.settings.frame_meter;
                self.settings.save();
                cx.notify();
            }
            Cmd::Background(background) => self.settings.set_background(background),
            Cmd::Tool(tool) => self.set_tool(tool, cx),
            Cmd::SelectAll => self.select_all(cx),
            Cmd::Delete => self.delete_selection(cx),
            Cmd::Recover => self.recover(cx),
            Cmd::ZoomIn => self.zoom_by(1.2, None, cx),
            Cmd::ZoomOut => self.zoom_by(1.0 / 1.2, None, cx),
            Cmd::ZoomReset => {
                let factor = self.doc().map(|d| 1.0 / d.zoom).unwrap_or(1.0);
                self.zoom_by(factor, None, cx)
            }
            Cmd::InterfaceZoom(larger) => self.zoom_interface(larger, window, cx),
            Cmd::NextTab(by) => self.switch_tab(by.into(), cx),
            Cmd::ItemsMenu => self.toggle_items_menu(window, cx),
            Cmd::ProjectPanel => self.toggle_project_panel(cx),
            Cmd::Home => self.show_home(cx),
            Cmd::RenameItem(id) => self.rename_item(&id, window, cx),
            Cmd::DuplicateItem(id) => self.duplicate_item(&id, cx),
            Cmd::RemoveItem(id) => self.remove_item(&id, window, cx),
            Cmd::Cancel if self.slides.show.is_some() => self.end_show(window, cx),
            Cmd::Cancel => self.cancel(window, cx),
            Cmd::Enter => {
                if !self.add_mind_topic(true, window, cx) {
                    self.rename(window, cx)
                }
            }
            Cmd::Branch => {
                self.add_mind_topic(false, window, cx);
            }
            Cmd::Format(flag) => self.toggle_format(flag, cx),
            Cmd::PaperStyle(style) => self.paper_style(style, cx),
            Cmd::AppMenu => self.toggle_app_menu(window, cx),
            Cmd::ToggleSide(side) => self.toggle_side(side, cx),
            Cmd::Quit => {
                self.on_quit();
                window.remove_window();
            }
        }
    }
}
