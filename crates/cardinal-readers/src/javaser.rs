//! Reader for Java Object Serialization streams, enough to open brModelo 3 and Astah files.
//!
//! [`parse`] decodes the whole stream eagerly into a [`Stream`]: an arena of [`Node`]s indexed by [`Handle`], plus the top-level [`Content`]. Nothing is interpreted at this level. The `nav` module adds [`Obj`], a cursor over the arena with typed field accessors and helpers for `java.util` collections, and `annotation` adds [`AnnotationReader`] for classes that write custom data (`writeObject`), such as `ArrayList` and `HashMap`.
//!
//! A `TC_RESET` restarts the wire handle numbering but keeps the arena, so top-level items read before it stay navigable (Astah ends its streams with one).Externalizable classes written with protocol 1 are rejected because their contents are opaque.
//!
//! Java Object Serialization Stream Protocol, version 5: https://docs.oracle.com/javase/8/docs/platform/serialization/spec/protocol.html

use std::fmt;

use thiserror::Error;

mod annotation;
mod nav;
mod parser;
#[cfg(test)]
mod tests;

pub use annotation::AnnotationReader;
pub use nav::Obj;
pub use parser::parse;

/// Whether `bytes` begin with the stream magic and version 5 (`AC ED 00 05`).
pub fn is_stream(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xAC, 0xED, 0x00, 0x05])
}

/// Why a stream could not be decoded.
#[derive(Debug, Error)]
pub enum SerError {
    #[error("not a Java serialization stream (bad magic)")]
    BadMagic,
    #[error("unsupported serialization version {0}")]
    BadVersion(u16),
    #[error("unexpected end of stream at byte {0}")]
    Eof(usize),
    #[error("unexpected type code 0x{code:02X} at byte {pos}")]
    UnexpectedTc { code: u8, pos: usize },
    #[error("invalid handle 0x{0:X}")]
    BadHandle(u32),
    #[error("externalizable class {0} written with protocol 1 cannot be decoded")]
    ExternalProtocol1(String),
    #[error("serialized exception in stream")]
    Exception,
    #[error("objects nested too deeply at byte {0}")]
    TooDeep(usize),
    #[error("{0}")]
    Shape(String),
}

pub type Result<T> = std::result::Result<T, SerError>;

/// Index of a node in [`Stream::nodes`], standing for a Java object reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Handle(pub usize);

/// A field or array element: a primitive or a reference to another node.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Byte(i8),
    Char(u16),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Ref(Handle),
}

impl Value {
    /// The referenced node, or `None` for primitives and null.
    pub fn as_handle(&self) -> Option<Handle> {
        match self {
            Value::Ref(handle) => Some(*handle),
            _ => None,
        }
    }
    /// Integral primitives widened to `i64`; `None` for everything else, including floats.
    pub fn as_i64(&self) -> Option<i64> {
        Some(match *self {
            Value::Byte(value) => value as i64,
            Value::Char(value) => value as i64,
            Value::Short(value) => value as i64,
            Value::Int(value) => value as i64,
            Value::Long(value) => value,
            _ => return None,
        })
    }
    /// Float and double, or any integral primitive converted to `f64`.
    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Value::Float(value) => Some(value as f64),
            Value::Double(value) => Some(value),
            _ => self.as_i64().map(|v| v as f64),
        }
    }
    /// The value of a boolean primitive.
    pub fn as_bool(&self) -> Option<bool> {
        match *self {
            Value::Bool(value) => Some(value),
            _ => None,
        }
    }
}

/// A field declaration inside a class descriptor.
#[derive(Clone, Debug)]
pub struct FieldDesc {
    pub name: String,
    /// Java type signature character, such as `I` for int or `L` for an object.
    pub type_code: u8,
    /// Type signature of object fields; `None` for primitives.
    pub class_name: Option<String>,
}

/// A class descriptor: name, serial version and field layout.
#[derive(Clone, Debug)]
pub struct ClassDesc {
    pub name: String,
    pub serial_version_uid: i64,
    /// `SC_*` bit flags: write method, serializable, externalizable, block data.
    pub flags: u8,
    pub fields: Vec<FieldDesc>,
    /// Descriptor of the parent class.
    pub super_class: Option<Handle>,
}

/// One item of a stream or of a class's custom data.
#[derive(Clone, Debug)]
pub enum Content {
    Value(Value),
    /// Raw block data, as written by `writeInt` and friends inside `writeObject`.
    Block(Vec<u8>),
}

/// The state one class in the hierarchy wrote for an object.
#[derive(Clone, Debug)]
pub struct ClassData {
    pub class_name: String,
    pub fields: Vec<(String, Value)>,
    /// Custom data written by the class's `writeObject`. Empty for classes using default serialization.
    pub annotation: Vec<Content>,
}

/// An entry of the handle arena.
#[derive(Clone, Debug)]
pub enum Node {
    /// Placeholder while the node is being read, so back references to an enclosing object resolve.
    Pending,
    Str(String),
    ClassDesc(ClassDesc),
    Class(Option<Handle>),
    /// Instance data, ordered from the topmost superclass to the object's own class.
    Object {
        class: Handle,
        data: Vec<ClassData>,
    },
    Array {
        class: Handle,
        items: Vec<Value>,
    },
    Enum {
        class: Handle,
        constant: String,
    },
}

/// A fully decoded stream.
pub struct Stream {
    pub nodes: Vec<Node>,
    /// Top-level items, normally one object.
    pub contents: Vec<Content>,
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Stream({} nodes, {} top-level)",
            self.nodes.len(),
            self.contents.len()
        )
    }
}
