//! Navigation over a decoded [`Stream`]: [`Obj`] is a cheap copyable view of one object node.
//!
//! Field lookups search the most derived class first, matching Java field hiding. Class names match either fully qualified or by simple name, because brModelo's classes are in packages the importer does not care about. The `java.util` helpers ([`Obj::list`], [`Obj::map_entries`]) re-read the private serialized form of the JDK classes, so they cover only the types brModelo files contain.

use super::*;

/// A borrowed view of an object (or array or enum) node in a [`Stream`].
#[derive(Clone, Copy)]
pub struct Obj<'s> {
    pub stream: &'s Stream,
    pub handle: Handle,
}

impl Stream {
    /// The node stored at `h`. Panics if `h` did not come from this stream.
    pub fn node(&self, h: Handle) -> &Node {
        &self.nodes[h.0]
    }

    /// Wraps the node at `h` as an [`Obj`].
    pub fn obj(&self, h: Handle) -> Obj<'_> {
        Obj {
            stream: self,
            handle: h,
        }
    }

    /// The first top-level object, if the stream has one.
    pub fn root(&self) -> Option<Obj<'_>> {
        self.contents.iter().find_map(|c| match c {
            Content::Value(Value::Ref(h)) => Some(self.obj(*h)),
            _ => None,
        })
    }

    /// Text of a string node, or the constant name of an enum node. `None` for anything else.
    pub fn str(&self, v: &Value) -> Option<&str> {
        match v {
            Value::Ref(h) => match self.node(*h) {
                Node::Str(s) => Some(s),
                Node::Enum { constant, .. } => Some(constant),
                _ => None,
            },
            _ => None,
        }
    }

    /// Fully qualified class name of the object, array or enum at `h`.
    pub fn class_name(&self, h: Handle) -> Option<&str> {
        let class = match self.node(h) {
            Node::Object { class, .. } | Node::Array { class, .. } | Node::Enum { class, .. } => {
                *class
            }
            _ => return None,
        };
        match self.node(class) {
            Node::ClassDesc(d) => Some(&d.name),
            _ => None,
        }
    }
}

impl<'s> Obj<'s> {
    /// Fully qualified class name, or an empty string for non-objects.
    pub fn class_name(&self) -> &'s str {
        self.stream.class_name(self.handle).unwrap_or("")
    }

    /// Class name without package or enclosing class.
    pub fn simple_name(&self) -> &'s str {
        let n = self.class_name();
        n.rsplit(['.', '$']).next().unwrap_or(n)
    }

    /// Per-class state, from the topmost superclass down to the object's own class.
    pub fn class_data(&self) -> &'s [ClassData] {
        match self.stream.node(self.handle) {
            Node::Object { data, .. } => data,
            _ => &[],
        }
    }

    /// True when any class in the hierarchy is `name`, qualified or simple.
    pub fn is_a(&self, name: &str) -> bool {
        self.class_data()
            .iter()
            .any(|cd| cd.class_name == name || cd.class_name.rsplit('.').next() == Some(name))
    }

    /// Value of the field `name`, taking the most derived class that declares it.
    ///
    /// Most-derived class first (Java field hiding semantics).
    pub fn field(&self, name: &str) -> Option<&'s Value> {
        self.class_data()
            .iter()
            .rev()
            .find_map(|cd| cd.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v))
    }

    /// Value of `name` as declared by the specific class `class`, bypassing field hiding.
    pub fn field_of(&self, class: &str, name: &str) -> Option<&'s Value> {
        self.class_data()
            .iter()
            .find(|cd| cd.class_name.rsplit('.').next() == Some(class))
            .and_then(|cd| cd.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v))
    }

    /// Field that references an object. `None` for null, primitives, strings and enum values.
    pub fn obj_field(&self, name: &str) -> Option<Obj<'s>> {
        self.field(name)
            .and_then(Value::as_handle)
            .filter(|h| self.stream.class_name(*h).is_some())
            .map(|h| self.stream.obj(h))
    }

    /// Field that references a string or enum constant.
    pub fn str_field(&self, name: &str) -> Option<&'s str> {
        self.field(name).and_then(|v| self.stream.str(v))
    }

    pub fn int_field(&self, name: &str) -> Option<i64> {
        self.field(name).and_then(Value::as_i64)
    }

    pub fn f64_field(&self, name: &str) -> Option<f64> {
        self.field(name).and_then(Value::as_f64)
    }

    pub fn bool_field(&self, name: &str) -> Option<bool> {
        self.field(name).and_then(Value::as_bool)
    }

    /// Elements of an array node, or `None` for any other node.
    pub fn array_items(&self) -> Option<&'s [Value]> {
        match self.stream.node(self.handle) {
            Node::Array { items, .. } => Some(items),
            _ => None,
        }
    }

    /// Custom data written by `class`'s `writeObject`, if that class is in the hierarchy.
    pub fn annotation_of(&self, class: &str) -> Option<AnnotationReader<'s>> {
        self.class_data()
            .iter()
            .find(|cd| cd.class_name == class || cd.class_name.rsplit('.').next() == Some(class))
            .map(|cd| AnnotationReader::new(self.stream, &cd.annotation))
    }

    /// Elements of an array, `ArrayList`, `LinkedList`, `ArrayDeque`, `Vector`, `HashSet` or `LinkedHashSet`. Returns an empty list for any other class or an unreadable payload.
    pub fn list(&self) -> Vec<Value> {
        if let Some(items) = self.array_items() {
            return items.to_vec();
        }
        match self.class_name() {
            "java.util.ArrayList" | "java.util.LinkedList" | "java.util.ArrayDeque" => {
                let Some(mut r) = self.annotation_of(self.class_name()) else {
                    return Vec::new();
                };
                // ArrayList writes its capacity (== size) as an int.
                let n = r.read_i32().unwrap_or(0);
                (0..n.max(0)).filter_map(|_| r.read_value()).collect()
            }
            "java.util.Vector" => self
                .obj_field("elementData")
                .map(|a| {
                    let count = self.int_field("elementCount").unwrap_or(0).max(0) as usize;
                    a.array_items()
                        .unwrap_or(&[])
                        .iter()
                        .take(count)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default(),
            "java.util.HashSet" | "java.util.LinkedHashSet" => {
                let Some(mut r) = self.annotation_of("java.util.HashSet") else {
                    return Vec::new();
                };
                let _cap = r.read_i32();
                let _lf = r.read_f32();
                let n = r.read_i32().unwrap_or(0);
                (0..n.max(0)).filter_map(|_| r.read_value()).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Key and value pairs of a `HashMap`, `Hashtable` or `TreeMap`; empty for other classes.
    pub fn map_entries(&self) -> Vec<(Value, Value)> {
        // Ints written before the entry count: HashMap buckets, Hashtable capacity; TreeMap has none.
        const MAPS: [(&str, usize); 3] = [
            ("java.util.HashMap", 1),
            ("java.util.Hashtable", 1),
            ("java.util.TreeMap", 0),
        ];
        let mut out = Vec::new();
        let Some((class, header_ints)) = MAPS.into_iter().find(|(class, _)| self.is_a(class))
        else {
            return out;
        };
        let Some(mut r) = self.annotation_of(class) else {
            return out;
        };
        for _ in 0..header_ints {
            let _ = r.read_i32();
        }
        let n = r.read_i32().unwrap_or(0);
        for _ in 0..n.max(0) {
            if let (Some(k), Some(v)) = (r.read_value(), r.read_value()) {
                out.push((k, v));
            }
        }
        out
    }

    /// Contents of a `byte[]` array. `None` when the node is not an array.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        self.array_items().map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_i64())
                .map(|b| b as u8)
                .collect()
        })
    }
}
