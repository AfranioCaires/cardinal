//! The application menu, the canvas context menu and the recent-file menu, all on the kit's `PopupMenu`.
//!
//! [`OpenMenu`] holds the open menu and the place it was opened at. `entries.rs` lists the rows for each [`Which`].
//! A row runs a [`crate::commands::Cmd`] after the menu has closed, so a command that opens a dialog can take focus.
//! The kit's menu owns the keyboard: arrows move, Right opens a submenu, Left goes back, Enter picks, Escape closes.
use crate::theme::tokens::space;
use crate::ui;
use std::time::Duration;
use web_time::Instant;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    anchored, deferred, point, px, Anchor, Context, DismissEvent, Entity, IntoElement, MouseButton,
    ParentElement, Pixels, Styled, Subscription, WeakEntity, Window,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::ActiveTheme as _;
use gpui_component::Side;
use gpui_kit_assets::IconName;

use crate::commands::Cmd;
use crate::shell::start::catalog::{self, Category};
use crate::shell::start::thumb::thumbnail;
use crate::tools::Tool;
use crate::workspace::Workspace;
use cardinal_core::DiagramKind;

mod entries;

/// The tallest a menu can be that starts `top` from the window's top edge and stays inside the window, so a long menu
/// scrolls instead of being cut at the kit's default of half the window, or pushed up over the trigger it hangs from.
fn fits_window(window: &Window, top: Pixels) -> Pixels {
    (window.viewport_size().height - top - px(space::GROUPS)).max(px(MENU_MIN_H))
}

/// The least height `fits_window` gives, so a menu opened low in a small window still shows some rows.
const MENU_MIN_H: f32 = 120.0;

/// The size of the sketch of a kind of diagram in a menu row.
const KIND_SKETCH_W: f32 = 28.0;
const KIND_SKETCH_H: f32 = 18.0;

/// How long after a menu closed a click on its own button is taken as the click that closed it.
const REOPEN_GUARD: Duration = Duration::from_millis(250);

#[derive(Clone)]
enum Entry {
    Item {
        label: String,
        cmd: Cmd,
        /// Whether the row is the current choice of its group, such as the workspace the window is in.
        checked: bool,
    },
    Sub {
        label: &'static str,
        items: Vec<(String, Cmd)>,
    },
    /// A heading over the rows of a group, not clickable.
    Heading(&'static str),
    /// Every kind of diagram, grouped by category, each row running the command `make` gives for its kind.
    Kinds {
        make: fn(DiagramKind) -> Cmd,
    },
    /// A submenu with `first` and then the [`Entry::Kinds`] rows.
    SubKinds {
        label: &'static str,
        first: Vec<(String, Cmd)>,
        make: fn(DiagramKind) -> Cmd,
    },
    Rule,
}

impl Entry {
    /// The row as text: its label, its shortcut and a mark for the checked one; `-` for a separator.
    #[cfg(test)]
    fn describe(&self) -> String {
        match self {
            Entry::Rule => "-".to_string(),
            Entry::Heading(label) => format!("# {label}"),
            Entry::Sub { label, .. } | Entry::SubKinds { label, .. } => label.to_string(),
            Entry::Kinds { .. } => "kinds".to_string(),
            Entry::Item {
                label,
                cmd,
                checked,
            } => {
                let hint = crate::workspace::actions::hint(cmd);
                let hint = if hint.is_empty() {
                    String::new()
                } else {
                    format!(" {hint}")
                };
                format!("{label}{hint}{}", if *checked { " checked" } else { "" })
            }
        }
    }

    fn item(label: &str, cmd: Cmd) -> Entry {
        Entry::choice(label, cmd, false)
    }

    fn choice(label: &str, cmd: Cmd, checked: bool) -> Entry {
        Entry::Item {
            label: label.to_string(),
            cmd,
            checked,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
/// Which menu the popup shows.
pub enum Which {
    #[default]
    App,
    Canvas,
    /// Actions on one recent file of the start screen, named by `Workspace::recent_menu`.
    Recent,
    /// The workspaces, with the actions that add one.
    Space,
    /// Rename, remove and search of the current workspace.
    SpaceActions,
    /// The diagrams and documents of the active project and the views of the shown diagram.
    Items,
    /// Closing the tab that was right-clicked, the others, those to its right, or all.
    TabActions,
    /// Rename, duplicate and remove of the item named by `Workspace::item_menu_target`.
    ItemActions,
    /// The kinds of diagram and the document that can be added to the active project.
    NewItem,
    /// Duplicate and remove of the slide shown.
    SlideActions,
    /// What "/" adds at an empty spot of the canvas.
    Insert,
    /// Showing the open presentation from the start, from the slide shown or with the presenter's view.
    Present,
}

impl Which {
    /// Whether the menu opens under a button or tab and must stay below it, rather than at the pointer where it may
    /// move up to fit.
    fn hangs_from_trigger(self) -> bool {
        matches!(
            self,
            Which::App
                | Which::Space
                | Which::SpaceActions
                | Which::Items
                | Which::NewItem
                | Which::TabActions
                | Which::Present
        )
    }
}

/// The menu that is open, and where.
pub struct OpenMenu {
    pub which: Which,
    menu: Entity<PopupMenu>,
    /// Window position of the menu's top left corner.
    at: gpui::Point<Pixels>,
    _dismiss: Subscription,
}

/// The shortcut of `cmd` in the key chip, in the colors of the kit's theme, when it has one.
fn shortcut(cmd: &Cmd) -> Option<impl Fn(&gpui::App) -> gpui::Div + Clone> {
    let hint = crate::workspace::actions::hint(cmd);
    (!hint.is_empty()).then_some(move |cx: &gpui::App| {
        let theme = cx.theme();
        ui::kbd_in(
            theme.muted.into(),
            theme.border.into(),
            theme.muted_foreground.into(),
            &hint,
        )
    })
}

/// The click handler of a menu row: runs `cmd` once the menu has closed.
fn runner(
    cmd: Cmd,
    workspace: WeakEntity<Workspace>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) {
    move |_, window, cx| {
        let (workspace, cmd) = (workspace.clone(), cmd.clone());
        window.defer(cx, move |window, cx| {
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| this.run_cmd(cmd, window, cx));
            }
        });
    }
}

/// A row for a kind of diagram: its sketch, as the start screen draws it, and its name.
fn kind_row(kind: DiagramKind, cmd: Cmd, workspace: WeakEntity<Workspace>) -> PopupMenuItem {
    let label = gpui::SharedString::from(kind.label());
    let shown = label.clone();
    let keys = shortcut(&cmd);
    PopupMenuItem::element(move |_, cx| {
        let theme = cx.theme();
        gpui::div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(px(space::GROUPS))
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(
                        gpui::div()
                            .w(px(KIND_SKETCH_W))
                            .h(px(KIND_SKETCH_H))
                            .flex_none()
                            .child(thumbnail(
                                kind,
                                theme.muted_foreground.into(),
                                theme.popover.into(),
                            )),
                    )
                    .child(shown.clone()),
            )
            .children(keys.as_ref().map(|keys| keys(cx)))
    })
    .accessibility_label(label)
    .on_click(runner(cmd, workspace))
}

/// The kinds of diagram under a heading per category, the categories the start screen lists them in.
fn kind_rows(
    menu: PopupMenu,
    make: fn(DiagramKind) -> Cmd,
    workspace: &WeakEntity<Workspace>,
) -> PopupMenu {
    let mut menu = menu;
    let mut first = true;
    for category in Category::ALL {
        let mut kinds = catalog::kinds(Some(category)).peekable();
        if kinds.peek().is_none() {
            continue;
        }
        if !first {
            menu = menu.separator();
        }
        first = false;
        menu = menu.label(category.label());
        for kind in kinds {
            menu = menu.item(kind_row(kind, make(kind), workspace.clone()));
        }
    }
    menu
}

/// Whether `cmd` removes or deletes something, so its row is drawn in the danger color.
fn destroys(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Delete
            | Cmd::RemoveItem(_)
            | Cmd::RemoveSpace
            | Cmd::RemoveView
            | Cmd::RemoveSlide
            | Cmd::ForgetRecent(_)
    )
}

/// The icon a menu row for `cmd` leads with, for the commands that have a familiar one. Lists of like rows (recent
/// files, languages, diagrams of a project) take none, so the icon column does not repeat one glyph down the menu.
fn menu_icon(cmd: &Cmd) -> Option<IconName> {
    Some(match cmd {
        Cmd::New(_) => IconName::FilePlus,
        Cmd::Open => IconName::FolderOpen,
        Cmd::Gallery => IconName::LayoutGrid,
        Cmd::Home => IconName::House,
        Cmd::ExportPng | Cmd::ExportSvg | Cmd::CopyImage => IconName::Image,
        Cmd::ExportPdf | Cmd::ExportText(_) | Cmd::AddPaper => IconName::FileText,
        Cmd::ExportDrawio | Cmd::ExportExcalidraw | Cmd::ExportPowerPoint | Cmd::ExportVisio => {
            IconName::Upload
        }
        Cmd::Close => IconName::X,
        Cmd::Undo => IconName::Undo2,
        Cmd::Redo => IconName::Redo2,
        Cmd::Copy | Cmd::CopyPath(_) | Cmd::CopyDrawio | Cmd::CopyExcalidraw => IconName::Copy,
        Cmd::Delete
        | Cmd::RemoveItem(_)
        | Cmd::RemoveSpace
        | Cmd::RemoveView
        | Cmd::RemoveSlide => IconName::Trash,
        Cmd::Duplicate | Cmd::DuplicateItem(_) | Cmd::DuplicateSlide => IconName::Files,
        Cmd::Rename | Cmd::RenameItem(_) | Cmd::RenameSpace => IconName::Pencil,
        Cmd::Lock => IconName::Lock,
        Cmd::Unlock(_) => IconName::LockOpen,
        Cmd::Present(_) | Cmd::PresentWithNotes => IconName::Play,
        Cmd::Settings => IconName::Settings,
        Cmd::About => IconName::Info,
        Cmd::SearchSpace | Cmd::Palette => IconName::Search,
        Cmd::RevealFile(_) | Cmd::OpenSpaceFolder => IconName::Folder,
        Cmd::Fit => IconName::Maximize,
        Cmd::Rotate(_) => IconName::RotateCw,
        Cmd::InsertPicture => IconName::ImagePlus,
        Cmd::LinkFrom(_) => IconName::Link,
        Cmd::AddPresentation => IconName::Presentation,
        Cmd::Properties => IconName::SlidersHorizontal,
        Cmd::Compare => IconName::SquareSplitVertical,
        Cmd::NewSpace | Cmd::NewView => IconName::Plus,
        _ => return None,
    })
}

/// The colors of a row's icon: muted, or the danger color on a row that destroys something.
#[derive(Clone, Copy)]
struct Tint {
    muted: gpui::Hsla,
    danger: gpui::Hsla,
}

impl Tint {
    fn of(cx: &gpui::App) -> Self {
        let theme = cx.theme();
        Self {
            muted: theme.muted_foreground,
            danger: theme.danger,
        }
    }
}

/// A menu row that runs `cmd` once the menu has closed. Every row is an element row, so the kit keeps it at the
/// menu row height whether or not it has a shortcut. The icon, when the command has one, leads the row, and the
/// check of a chosen row closes it.
fn row(
    label: String,
    cmd: Cmd,
    chosen: bool,
    workspace: WeakEntity<Workspace>,
    tint: Tint,
) -> PopupMenuItem {
    let checked =
        chosen || matches!(&cmd, Cmd::Language(code) if *code == cardinal_i18n::language());
    let danger = destroys(&cmd);
    let icon = menu_icon(&cmd).map(|name| {
        gpui_component::Icon::new(name).text_color(if danger { tint.danger } else { tint.muted })
    });
    let run = runner(cmd.clone(), workspace);
    let kbd = shortcut(&cmd);
    // A row with a shortcut draws its own check; the others leave it to the kit, on the side the menu puts it.
    let own_check = kbd.is_some();
    let text = gpui::SharedString::from(label);
    let shown = text.clone();
    let workspace_row = matches!(cmd, Cmd::Space(_));
    let initial: gpui::SharedString = text
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default()
        .into();
    let item = PopupMenuItem::element(move |_, cx| {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let check = move || {
            crate::ui::icon_sized(
                IconName::Check,
                foreground.into(),
                crate::ui::Region::Indicator,
            )
        };
        gpui::div()
            .flex()
            .flex_1()
            .min_w(px(0.0))
            .items_center()
            .justify_between()
            .gap(px(space::GROUPS))
            .when(danger, |row| row.text_color(theme.danger))
            .child(
                gpui::div()
                    .flex()
                    .min_w(px(0.0))
                    .items_center()
                    .gap(px(space::INSIDE))
                    .child(gpui::div().min_w(px(0.0)).truncate().child(shown.clone())),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(space::RELATED))
                    .children(kbd.as_ref().map(|kbd| kbd(cx)))
                    .when(checked && own_check && !workspace_row, |row| {
                        row.child(check())
                    })
                    .when(workspace_row, |row| {
                        row.child(
                            gpui::div()
                                .w(px(16.0))
                                .flex()
                                .justify_center()
                                .children(checked.then(check)),
                        )
                    }),
            )
    })
    .checked(checked && !own_check)
    .accessibility_label(text)
    .on_click(run)
    .when(workspace_row, |item| {
        item.leading(move |_, cx| {
            let theme = cx.theme();
            gpui::div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(ui::radius(ui::Component::Chip))
                .border_1()
                .border_color(theme.border)
                .text_size(ui::text_size(ui::TextRole::Chip))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(initial.clone())
        })
    });
    match icon {
        Some(icon) => item.icon(icon),
        None => item,
    }
}

/// Fills `menu` with `entries`, the submenus included.
fn fill(
    menu: PopupMenu,
    entries: &[Entry],
    workspace: &WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let mut menu = menu;
    let tint = Tint::of(cx);
    for entry in entries {
        menu = match entry {
            Entry::Rule => menu.separator(),
            Entry::Heading(label) => menu.label(*label),
            Entry::Item {
                label,
                cmd,
                checked,
            } => menu.item(row(
                label.clone(),
                cmd.clone(),
                *checked,
                workspace.clone(),
                tint,
            )),
            Entry::Kinds { make } => kind_rows(menu, *make, workspace),
            Entry::SubKinds { label, first, make } => {
                let (first, make, workspace) = (first.clone(), *make, workspace.clone());
                menu.submenu(*label, window, cx, move |submenu, window, _| {
                    let mut submenu =
                        first
                            .iter()
                            .fold(submenu.check_side(Side::Right), |menu, (label, cmd)| {
                                menu.item(row(
                                    label.clone(),
                                    cmd.clone(),
                                    false,
                                    workspace.clone(),
                                    tint,
                                ))
                            });
                    if !first.is_empty() {
                        submenu = submenu.separator();
                    }
                    kind_rows(submenu, make, &workspace)
                        .max_h(fits_window(window, px(0.0)))
                        .scrollable(true)
                })
            }
            Entry::Sub { label, items } => {
                let items = items.clone();
                let workspace = workspace.clone();
                menu.submenu(*label, window, cx, move |submenu, window, _| {
                    let submenu =
                        items
                            .iter()
                            .fold(submenu.check_side(Side::Right), |menu, (label, cmd)| {
                                menu.item(row(
                                    label.clone(),
                                    cmd.clone(),
                                    false,
                                    workspace.clone(),
                                    tint,
                                ))
                            });
                    submenu.max_h(fits_window(window, px(0.0))).scrollable(true)
                })
            }
        };
    }
    menu
}

impl Workspace {
    /// Builds the menu `which` and shows it with its top left corner at `at`.
    pub(crate) fn show_menu(
        &mut self,
        which: Which,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = self.menu_entries(which);
        let top = if which.hangs_from_trigger() {
            at.y
        } else {
            px(0.0)
        };
        let workspace = cx.entity().downgrade();
        let canvas = self.canvas_focus.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            fill(
                menu.action_context(canvas),
                &entries,
                &workspace,
                window,
                cx,
            )
            .max_h(fits_window(window, top))
            .scrollable(true)
        });
        let dismiss = cx.subscribe(&menu, move |this, _, _: &DismissEvent, cx| {
            this.app_menu = None;
            this.menu_closed = Some((which, Instant::now()));
            cx.notify();
        });
        gpui::Focusable::focus_handle(&menu, cx).focus(window, cx);
        self.app_menu = Some(OpenMenu {
            which,
            menu,
            at,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// Draws the open menu above everything, kept inside the window, or nothing when none is open.
    pub(crate) fn render_app_menu(&self) -> impl IntoElement {
        let open = self.app_menu.as_ref();
        gpui::div().children(open.map(|open| {
            deferred(
                anchored()
                    .position(open.at)
                    .snap_to_window_with_margin(px(8.0))
                    .anchor(Anchor::TopLeft)
                    .child(open.menu.clone()),
            )
            .with_priority(gpui_base::POPUP_PRIORITY)
        }))
    }

    /// Opens the context menu at `at`.
    /// A right-click on an unselected element selects it first and one on empty canvas clears the selection.
    /// The popup is moved up or left when it would run off the window.
    pub(crate) fn open_canvas_menu(
        &mut self,
        at: gpui::Point<gpui::Pixels>,
        hit: Option<cardinal_core::ElementId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let locked = hit.filter(|id| doc.diagram.get(*id).is_some_and(|e| e.locked));
        match (hit, locked) {
            (_, Some(_)) => {}
            (Some(id), None) if !doc.selection.contains(&id) => doc.select(vec![id]),
            (None, _) => doc.select(Vec::new()),
            _ => {}
        }
        self.menu_locked = locked;
        self.inspector.invalidate();
        self.menu_at = (f32::from(at.x), f32::from(at.y));
        self.app_menu = None;
        self.show_menu(Which::Canvas, point(at.x + px(2.0), at.y), window, cx);
    }

    /// Inserts an element of `tool` at window position `(x, y)` by replaying a left click, then starts renaming it when something was created.
    pub(crate) fn insert_at(
        &mut self,
        tool: Tool,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_tool(tool, cx);
        let ev = gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: gpui::point(px(x), px(y)),
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        };
        let before = self.doc().map(|d| d.diagram.elements.len()).unwrap_or(0);
        self.mouse_down(&ev, window, cx);
        self.tool = Tool::Select;
        self.drag = crate::workspace::Drag::None;
        let after = self.doc().map(|d| d.diagram.elements.len()).unwrap_or(0);
        if after > before || matches!(tool, Tool::Field | Tool::KeyField) {
            self.rename(window, cx);
        }
    }

    /// Opens the actions menu of the recent file `path` at window position `at`.
    pub(crate) fn open_recent_menu(
        &mut self,
        path: std::path::PathBuf,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.recent_menu = Some(path);
        self.show_menu(
            Which::Recent,
            point(at.x + px(2.0), at.y + px(2.0)),
            window,
            cx,
        );
    }

    /// Opens the actions menu of the current workspace at window position `at`.
    pub(crate) fn open_space_actions_menu(
        &mut self,
        at: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_menu(
            Which::SpaceActions,
            point(at.x + px(2.0), at.y + px(2.0)),
            window,
            cx,
        );
    }

    /// Opens or closes the menu of the active project's items under the project name.
    pub(crate) fn toggle_items_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.doc().is_none() {
            return;
        }
        let left = self.project_x.get();
        self.toggle_menu(Which::Items, left, window, cx);
    }

    /// Opens the actions on item `id` of the active project at window position `at`.
    pub(crate) fn open_item_actions_menu(
        &mut self,
        id: cardinal_core::project::ModelId,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.item_menu_target = Some(id);
        self.show_menu(Which::ItemActions, at, window, cx);
    }

    /// Opens the menu that adds a diagram or document to the active project at window position `at`.
    pub(crate) fn open_new_item_menu(
        &mut self,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_menu(Which::NewItem, at, window, cx);
    }

    /// Opens the actions on a tab at window position `at`.
    pub(crate) fn open_tab_actions_menu(
        &mut self,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_menu(Which::TabActions, at, window, cx);
    }

    /// Opens or closes the application menu.
    pub(crate) fn toggle_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_menu(Which::App, 6.0, window, cx);
    }

    /// Opens `which` with its left edge at `left`, or closes it when that menu is already open.
    pub(crate) fn toggle_menu(
        &mut self,
        which: Which,
        left: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_menu_at(which, point(px(left), px(38.0)), window, cx);
    }

    /// Like [`Workspace::toggle_menu`], with the menu's top left corner at `at`.
    pub(crate) fn toggle_menu_at(
        &mut self,
        which: Which,
        at: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was = self.app_menu.take().map(|open| open.which);
        let just_closed = self
            .menu_closed
            .take()
            .is_some_and(|(shut, at)| shut == which && at.elapsed() < REOPEN_GUARD);
        if was != Some(which) && !just_closed {
            self.show_menu(which, at, window, cx);
        } else {
            self.canvas_focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Closes the open menu, if any.
    pub(crate) fn close_app_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app_menu.take().is_some() {
            self.canvas_focus.focus(window, cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::shell::modal::tests::{settle, window};
    use gpui::TestAppContext;

    #[cfg(not(target_family = "wasm"))]
    #[gpui::test]
    fn the_workspace_menu_has_the_rows_of_the_editor_board(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let base = std::env::temp_dir().join(format!("cardinal-menu-rows-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        workspace.update(cx, |this, _| {
            this.settings.spaces.clear();
            assert!(this.settings.enter_space(&base.join("a"), "Alfa").is_ok());
            assert!(this.settings.enter_space(&base.join("b"), "Beta").is_ok());
            assert!(this.settings.enter_space(&base.join("a"), "Alfa").is_ok());
        });
        let describe = |entries: Vec<super::Entry>| -> Vec<String> {
            entries.iter().map(super::Entry::describe).collect()
        };
        let rows = workspace.read_with(cx, |this, _| describe(this.space_entries()));
        assert_eq!(
            rows,
            [
                "Alfa Ctrl Alt 1 checked".to_string(),
                "Beta Ctrl Alt 2".to_string(),
                "-".to_string(),
                cardinal_i18n::tr!("menu.space_new").to_string(),
                cardinal_i18n::tr!("menu.space_open").to_string(),
            ]
        );
        let actions = workspace.read_with(cx, |this, _| describe(this.space_actions_entries()));
        assert_eq!(actions[0], cardinal_i18n::tr!("menu.space_rename"));
        assert!(actions
            .iter()
            .any(|row| row == cardinal_i18n::tr!("menu.space_remove")));
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn arrows_walk_the_app_menu_and_enter_runs_the_row(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.toggle_app_menu(window, cx)));
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.app_menu.is_some()));
        cx.simulate_keystrokes("down down down enter");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.app_menu.is_none()));
        assert!(workspace.read_with(cx, |this, _| this.gallery_open));
    }

    #[gpui::test]
    fn right_opens_a_submenu_and_enter_picks_inside_it(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.toggle_app_menu(window, cx)));
        settle(cx);
        cx.simulate_keystrokes("down down right enter");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.app_menu.is_none()));
        assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 1);
    }

    #[gpui::test]
    fn escape_closes_the_app_menu_and_returns_focus_to_the_canvas(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let canvas = workspace.read_with(cx, |this, _| this.canvas_focus.clone());
        cx.update(|window, cx| canvas.focus(window, cx));
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.toggle_app_menu(window, cx)));
        settle(cx);
        assert!(!cx.update(|window, _| canvas.is_focused(window)));
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.app_menu.is_none()));
        assert!(cx.update(|window, _| canvas.is_focused(window)));
    }
}
