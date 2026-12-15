use gpui::{AnyElement, App, Bounds, Context, Entity, InteractiveElement, Pixels, Size, Window};

use crate::theme::Tokens;
use crate::workspace::Workspace;

pub fn attach(_workspace: &Entity<Workspace>, _window: &mut Window, _cx: &mut App) {}

pub fn bind_keys(_cx: &mut App) {}

pub fn wire<E: InteractiveElement>(element: E, _cx: &mut Context<Workspace>) -> E {
    element
}

pub fn overlay(
    _tokens: &Tokens,
    _status_shown: bool,
    _canvas: Bounds<Pixels>,
    _window_size: Size<Pixels>,
    _cx: &App,
) -> Option<AnyElement> {
    None
}
