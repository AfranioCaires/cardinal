use crate::{
    AnyElement, App, Bounds, Element, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
    Pixels, Point, Window, point,
};

/// Builds a `Scaled` element, which paints `child` and everything in it `scale` times its size,
/// around its center, without changing its layout.
pub fn scaled(scale: f32, child: impl IntoElement) -> Scaled {
    Scaled {
        child: child.into_any_element(),
        scale,
        origin: point(0.5, 0.5),
        offset: Point::default(),
        at_rest: true,
    }
}

/// An element that scales what its child paints, as a CSS transform does. Hitboxes stay where the
/// child was laid out.
pub struct Scaled {
    child: AnyElement,
    scale: f32,
    origin: Point<f32>,
    offset: Point<Pixels>,
    at_rest: bool,
}

impl Scaled {
    /// Sets the point that stays in place, as a share of the child's width and height.
    pub fn around(mut self, origin: Point<f32>) -> Self {
        self.origin = origin;
        self
    }

    /// Moves the scaled child by `offset`, which isn't scaled.
    pub fn moved(mut self, offset: Point<Pixels>) -> Self {
        self.offset = offset;
        self
    }

    /// Whether the scale is changing from frame to frame. Text is then stretched, and rasterized at
    /// its scaled size only once the scale stands still.
    pub fn moving(mut self, moving: bool) -> Self {
        self.at_rest = !moving;
        self
    }

    fn offset(&self, bounds: Bounds<Pixels>) -> Point<Pixels> {
        let fixed = point(
            bounds.origin.x + bounds.size.width * self.origin.x,
            bounds.origin.y + bounds.size.height * self.origin.y,
        );
        fixed.map(|value| value * (1.0 - self.scale)) + self.offset
    }
}

impl Element for Scaled {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<crate::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let offset = self.offset(bounds);
        window.with_element_scale(self.scale, offset, self.at_rest, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let offset = self.offset(bounds);
        window.with_element_scale(self.scale, offset, self.at_rest, |window| {
            self.child.paint(window, cx);
        });
    }
}
