//! Typed reads over the custom data a class wrote in `writeObject`.
//!
//! Primitives in that data are packed into block-data chunks that may split a value; objects appear between chunks as separate items. [`AnnotationReader`] reassembles values in that order, which is how `java.util` collections are decoded in `nav`.

use super::*;

/// Cursor over one class's custom data. Every read returns `None` when the next item has the wrong kind or the data runs out.
///
/// Mimics ObjectInputStream: primitives come from block data (possibly split across blocks), objects from interleaved items.
pub struct AnnotationReader<'s> {
    stream: &'s Stream,
    items: &'s [Content],
    idx: usize,
    off: usize,
}

impl<'s> AnnotationReader<'s> {
    pub(super) fn new(stream: &'s Stream, items: &'s [Content]) -> Self {
        Self {
            stream,
            items,
            idx: 0,
            off: 0,
        }
    }

    fn read_bytes(&mut self, len: usize) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            match self.items.get(self.idx)? {
                Content::Block(block) => {
                    let take = (len - out.len()).min(block.len() - self.off);
                    out.extend_from_slice(&block[self.off..self.off + take]);
                    self.off += take;
                    if self.off == block.len() {
                        self.idx += 1;
                        self.off = 0;
                    }
                }
                Content::Value(_) => return None,
            }
        }
        Some(out)
    }

    pub fn read_i32(&mut self) -> Option<i32> {
        self.read_bytes(4)
            .and_then(|b| b.try_into().ok())
            .map(i32::from_be_bytes)
    }
    pub fn read_i64(&mut self) -> Option<i64> {
        self.read_bytes(8)
            .and_then(|b| b.try_into().ok())
            .map(i64::from_be_bytes)
    }
    pub fn read_f32(&mut self) -> Option<f32> {
        self.read_i32().map(|v| f32::from_bits(v as u32))
    }
    pub fn read_f64(&mut self) -> Option<f64> {
        self.read_i64().map(|v| f64::from_bits(v as u64))
    }
    pub fn read_bool(&mut self) -> Option<bool> {
        self.read_bytes(1).map(|b| b[0] != 0)
    }

    /// Reads the next object slot. Fails if unread block bytes remain, because those belong to a primitive read.
    pub fn read_value(&mut self) -> Option<Value> {
        while let Some(Content::Block(block)) = self.items.get(self.idx) {
            if self.off < block.len() {
                return None;
            }
            self.idx += 1;
            self.off = 0;
        }
        match self.items.get(self.idx)? {
            Content::Value(value) => {
                self.idx += 1;
                Some(value.clone())
            }
            Content::Block(_) => None,
        }
    }

    /// Reads the next item as an object reference and resolves it.
    pub fn read_obj(&mut self) -> Option<Obj<'s>> {
        let stream = self.stream;
        self.read_value()
            .and_then(|v| v.as_handle())
            .map(|h| stream.obj(h))
    }
}
