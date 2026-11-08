//! The command vocabulary shared by the palette, menus and shortcuts, and its dispatcher.
use super::*;

#[derive(Clone)]
/// One user-invocable action.
/// Commands carry their parameters (a diagram kind, a path, a position) so the same value can be listed in the palette and run later.
pub enum Cmd {
    New(DiagramKind),
    Open,
    OpenRecent(std::path::PathBuf),
    Save,
    SaveAs,
    Close,
    Undo,
    Redo,
    Primary,
    SideMermaid,
    ExportPng,
    ExportSvg,
    ExportPdf,
    Normalize,
    Print,
    Fit,
    Theme,
    About,
    Language(&'static str),
    Palette,
    InsertAt(Tool, f32, f32),
    Rename,
    Properties,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Snap,
    Family(&'static str),
    Mode(crate::themes::Mode),
    Accent(&'static str),
    Background(crate::io::Background),
    Minimap,
    Pins,
    Tool(Tool),
    SelectAll,
    Delete,
    Recover,
    AddModel(DiagramKind),
    SwitchModel(cardinal_core::project::ModelId),
    RemoveModel,
    Organize,
    Tidy,
    ExportText(crate::workspace::exports::TextExport),
    Import(crate::workspace::imports::ImportKind),
    SuggestConceptual,
    Side(crate::panels::side::Side),
    Reveal(cardinal_core::ElementId),
    Connect,
    SidePanel,
    NewView,
    View(Option<String>),
    RemoveView,
    Arrange(crate::canvas::guides::Arrange),
}

impl Workspace {
    /// Executes `cmd` against the workspace.
    /// Side-panel commands also unhide the side panel.
    pub fn run_cmd(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Cmd::New(k) => self.new_doc(k, cx),
            Cmd::Open => self.open_dialog(cx),
            Cmd::AddModel(k) => self.add_model(k, cx),
            Cmd::SwitchModel(id) => self.switch_model(&id, cx),
            Cmd::RemoveModel => self.remove_active_model(window, cx),
            Cmd::OpenRecent(p) => self.open_path(&p, cx),
            Cmd::Save => {
                self.save(false, cx);
            }
            Cmd::SaveAs => {
                self.save(true, cx);
            }
            Cmd::Close => {
                if let Some(i) = self.active {
                    self.close_tab(i, window, cx)
                }
            }
            Cmd::Undo => self.undo(false, cx),
            Cmd::Redo => self.undo(true, cx),
            Cmd::Primary => self.primary_action(cx),
            Cmd::Side(s) => {
                self.side = s;
                self.settings.side_hidden = false;
            }
            Cmd::SideMermaid => {
                self.side = Side::Text;
                self.settings.side_hidden = false;
                self.panes.dsl_mermaid = true;
                self.panes.dsl_source = None;
            }
            Cmd::Reveal(id) => self.reveal(id, cx),
            Cmd::Connect => self.open_connect(window, cx),
            Cmd::SidePanel => self.toggle_side_panel(cx),
            Cmd::NewView => self.add_view_from_selection(cx),
            Cmd::View(id) => self.set_view(id, cx),
            Cmd::RemoveView => self.remove_active_view(cx),
            Cmd::ExportPng => self.export(true, cx),
            Cmd::ExportSvg => self.export(false, cx),
            Cmd::ExportPdf => self.export_pdf(cx),
            Cmd::Print => self.print(cx),
            Cmd::Normalize => {
                self.side = crate::panels::side::Side::Check;
                self.settings.side_hidden = false;
                self.load_table_fds(window, cx);
            }
            Cmd::Fit => self.zoom_fit(cx),
            Cmd::Organize => self.organize(cx),
            Cmd::ExportText(f) => self.export_text(f, cx),
            Cmd::Import(k) => self.import_dialog(k, cx),
            Cmd::SuggestConceptual => self.suggest_conceptual(cx),
            Cmd::Tidy => self.tidy(cx),
            Cmd::Arrange(a) => self.arrange(a, cx),
            Cmd::Theme => self.toggle_theme(window, cx),
            Cmd::About => self.open_about(window, cx),
            Cmd::Language(code) => {
                cardinal_i18n::set_language(code);
                self.settings.language = Some(code.to_string());
                self.settings.save();
                cx.notify();
            }
            Cmd::Palette => self.open_palette(window, cx),
            Cmd::InsertAt(tool, x, y) => self.insert_at(tool, x, y, window, cx),
            Cmd::Rename => self.rename(window, cx),
            Cmd::Properties => {
                self.reveal_properties(cx);
            }
            Cmd::Copy => self.copy(false, cx),
            Cmd::Cut => self.copy(true, cx),
            Cmd::Paste => self.paste(16.0, cx),
            Cmd::Duplicate => self.duplicate(cx),
            Cmd::Snap => self.toggle_snap(cx),
            Cmd::Family(id) => self.set_family(id, window, cx),
            Cmd::Mode(m) => self.set_mode(m, window, cx),
            Cmd::Accent(id) => self.set_accent(id, window, cx),
            Cmd::Minimap => self.toggle_minimap(cx),
            Cmd::Pins => {
                self.settings.hide_pins = !self.settings.hide_pins;
                self.settings.save();
                cx.notify();
            }
            Cmd::Background(b) => self.settings.set_background(b),
            Cmd::Tool(t) => self.set_tool(t, cx),
            Cmd::SelectAll => self.select_all(cx),
            Cmd::Delete => self.delete_selection(cx),
            Cmd::Recover => self.recover(cx),
        }
    }
}
