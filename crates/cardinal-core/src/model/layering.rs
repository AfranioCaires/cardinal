use super::{Diagram, ElementId, Layer, LayerId};

impl Diagram {
    /// Adds a layer named `name` in front of the others and returns it. A diagram without layers first gets one named
    /// `first` for what it already holds.
    pub fn add_layer(&mut self, name: &str, first: &str) -> LayerId {
        if self.layers.is_empty() {
            self.layers.push(Layer::new(LayerId(1), first));
        }
        let id = self.next_layer_id();
        self.layers.push(Layer::new(id, name));
        id
    }

    /// Removes layer `id` and everything on it. The last layer stays.
    pub fn remove_layer(&mut self, id: LayerId) {
        if self.layers.len() < 2 {
            return;
        }
        let Some(at) = self.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let doomed: Vec<ElementId> = self
            .elements
            .iter()
            .filter(|e| self.layer_index(e) == at)
            .map(|e| e.id)
            .collect();
        self.remove(&doomed);
        self.pin_layers();
        self.layers.remove(at);
        self.unpin_layers();
    }

    /// Moves layer `id` one step toward the front, or toward the back when `back` is set.
    pub fn shift_layer(&mut self, id: LayerId, back: bool) {
        let Some(at) = self.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let to = [at.checked_add(1), at.checked_sub(1)][back as usize]
            .filter(|i| *i < self.layers.len());
        let Some(to) = to else { return };
        self.pin_layers();
        self.layers.swap(at, to);
        self.unpin_layers();
    }

    /// Puts `ids`, and everything they hold, on layer `to`.
    pub fn move_to_layer(&mut self, ids: &[ElementId], to: LayerId) {
        let first = self.layers.first().map(|l| l.id);
        let layer = (first != Some(to)).then_some(to);
        let mut all = ids.to_vec();
        all.extend(self.held_by(ids));
        for e in self.elements.iter_mut().filter(|e| all.contains(&e.id)) {
            e.layer = layer;
        }
    }

    /// Gives every element its layer's id, so that reordering [`Diagram::layers`] does not move the ones on the first.
    fn pin_layers(&mut self) {
        let ids: Vec<Option<LayerId>> = self
            .elements
            .iter()
            .map(|e| self.layers.get(self.layer_index(e)).map(|l| l.id))
            .collect();
        for (e, id) in self.elements.iter_mut().zip(ids) {
            e.layer = id;
        }
    }

    /// Undoes [`Diagram::pin_layers`]: elements on the first layer go back to `None`.
    fn unpin_layers(&mut self) {
        let first = self.layers.first().map(|l| l.id);
        for e in self.elements.iter_mut().filter(|e| e.layer == first) {
            e.layer = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiagramKind, ElementKind, Rect};

    #[test]
    fn layers_keep_their_elements_when_reordered_and_take_them_when_removed() {
        let mut d = Diagram::new(DiagramKind::Free, "t");
        let a = d.add(ElementKind::Text, Rect::new(0.0, 0.0, 10.0, 10.0), "a");
        let b = d.add(ElementKind::Text, Rect::new(20.0, 0.0, 10.0, 10.0), "b");
        let top = d.add_layer("Top", "Base");
        d.move_to_layer(&[b], top);
        assert_eq!(d.layers.len(), 2);
        assert_eq!(d.get(a).unwrap().layer, None);
        d.shift_layer(top, true);
        assert_eq!(d.layers[0].id, top);
        assert_eq!(d.get(b).unwrap().layer, None);
        assert_eq!(d.get(a).unwrap().layer, Some(LayerId(1)));
        d.shift_layer(top, true);
        assert_eq!(d.layers[0].id, top);
        d.remove_layer(LayerId(1));
        assert!(d.get(a).is_none());
        assert_eq!(d.layers.len(), 1);
        d.remove_layer(top);
        assert!(d.get(b).is_some());
    }
}
