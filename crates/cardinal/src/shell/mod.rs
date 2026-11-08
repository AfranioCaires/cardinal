//! Window chrome around the canvas: title bar with document tabs, tool rail, status bar, start screen, model bar and the app and context menus.
//!
//! Everything here is a `render_*` method on [`crate::workspace::Workspace`] plus the small amount of state it needs (`app_menu`, `rail_menu`).
//! The shell reads the workspace but performs actions by running a [`crate::panels::palette::Cmd`], so menus, shortcuts and the palette share one code path.
pub mod appmenu;
pub mod models;
pub mod rail;
pub mod start;
pub mod status;
pub mod titlebar;
pub mod views;
