use gpui::{AnyElement, App, Bounds, Entity, Pixels, Size, Window};

use crate::theme::Tokens;
use crate::workspace::Workspace;

pub fn attach(_workspace: &Entity<Workspace>, _window: &mut Window, _cx: &mut App) {}

pub fn began(_cx: &App) {}

pub fn overlay(
    _visible: bool,
    _tokens: &Tokens,
    _status_shown: bool,
    _minimap_shown: bool,
    _canvas: Bounds<Pixels>,
    _window_size: Size<Pixels>,
    _cx: &App,
) -> Option<AnyElement> {
    None
}
