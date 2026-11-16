//! Wire-format decoder for [`parse`].
//!
//! Implements the grammar of the serialization protocol, version 5. Handles are numbered by the order in which `new_handle` is called, which has to match the order the Java writer used, so a node is registered (as [`Node::Pending`]) before its children are read. Strings are decoded from Java modified UTF-8.

use super::*;

const STREAM_MAGIC: u16 = 0xACED;
const STREAM_VERSION: u16 = 5;
const BASE_HANDLE: u32 = 0x7E_0000;

const TC_NULL: u8 = 0x70;
const TC_REFERENCE: u8 = 0x71;
const TC_CLASSDESC: u8 = 0x72;
const TC_OBJECT: u8 = 0x73;
const TC_STRING: u8 = 0x74;
const TC_ARRAY: u8 = 0x75;
const TC_CLASS: u8 = 0x76;
const TC_BLOCKDATA: u8 = 0x77;
const TC_ENDBLOCKDATA: u8 = 0x78;
const TC_RESET: u8 = 0x79;
const TC_BLOCKDATALONG: u8 = 0x7A;
const TC_EXCEPTION: u8 = 0x7B;
const TC_LONGSTRING: u8 = 0x7C;
const TC_PROXYCLASSDESC: u8 = 0x7D;
const TC_ENUM: u8 = 0x7E;

const SC_WRITE_METHOD: u8 = 0x01;
const SC_SERIALIZABLE: u8 = 0x02;
const SC_EXTERNALIZABLE: u8 = 0x04;
const SC_BLOCK_DATA: u8 = 0x08;

/// Decodes a complete serialization stream.
///
/// Fails on a bad magic number or version, truncated data, unknown type codes and dangling references.
pub fn parse(bytes: &[u8]) -> Result<Stream> {
    // Objects nest as deep as the graph the writer walked (Astah models reach tens of thousands of levels)
    // and the decoder recurses once per level, so it runs on a thread with room for `MAX_DEPTH` levels.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("javaser".into())
            .stack_size(PARSE_STACK)
            .spawn_scoped(scope, || parse_here(bytes))
            .map_or_else(
                |_| parse_here(bytes),
                |t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
            )
    })
}

/// Nesting levels the decoder accepts; deeper streams fail with [`SerError::TooDeep`].
const MAX_DEPTH: usize = 100_000;
/// Stack of the decoding thread, comfortably more than `MAX_DEPTH` levels need. It is reserved address
/// space; only the pages a stream actually reaches are committed.
const PARSE_STACK: usize = 2 << 30;

fn parse_here(bytes: &[u8]) -> Result<Stream> {
    let mut parser = Parser {
        depth: 0,
        buf: bytes,
        pos: 0,
        nodes: Vec::new(),
        base: 0,
    };
    if parser.u16()? != STREAM_MAGIC {
        return Err(SerError::BadMagic);
    }
    let version = parser.u16()?;
    if version != STREAM_VERSION {
        return Err(SerError::BadVersion(version));
    }
    let mut contents = Vec::new();
    while parser.pos < parser.buf.len() {
        if parser.peek()? == TC_RESET {
            parser.pos += 1;
            parser.reset();
            continue;
        }
        contents.push(parser.content()?);
    }
    Ok(Stream {
        nodes: parser.nodes,
        contents,
    })
}

struct Parser<'a> {
    buf: &'a [u8],
    pos: usize,
    nodes: Vec<Node>,
    /// Objects being read, the outermost included.
    depth: usize,
    /// Arena index of wire handle `BASE_HANDLE`: 0 until the first `TC_RESET`, then the arena length at the last reset.
    base: usize,
}

impl<'a> Parser<'a> {
    /// Starts a new handle numbering. Nodes read before stay in the arena, so values that already refer to them keep resolving.
    fn reset(&mut self) {
        self.base = self.nodes.len();
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(len).ok_or(SerError::Eof(self.pos))?;
        if end > self.buf.len() {
            return Err(SerError::Eof(self.pos));
        }
        let bytes = &self.buf[self.pos..end];
        self.pos = end;
        Ok(bytes)
    }
    fn peek(&self) -> Result<u8> {
        self.buf
            .get(self.pos)
            .copied()
            .ok_or(SerError::Eof(self.pos))
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let pos = self.pos;
        self.take(N)?.try_into().map_err(|_| SerError::Eof(pos))
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(u8::from_be_bytes(self.array()?))
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }
    fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_be_bytes(self.array()?))
    }

    fn utf(&mut self) -> Result<String> {
        let len = self.u16()? as usize;
        Ok(decode_modified_utf8(self.take(len)?))
    }
    fn long_utf(&mut self) -> Result<String> {
        let len = self.i64()? as usize;
        Ok(decode_modified_utf8(self.take(len)?))
    }

    fn new_handle(&mut self) -> Handle {
        self.nodes.push(Node::Pending);
        Handle(self.nodes.len() - 1)
    }

    fn content(&mut self) -> Result<Content> {
        match self.peek()? {
            TC_BLOCKDATA => {
                self.pos += 1;
                let len = self.u8()? as usize;
                Ok(Content::Block(self.take(len)?.to_vec()))
            }
            TC_BLOCKDATALONG => {
                self.pos += 1;
                let len = self.i32()? as usize;
                Ok(Content::Block(self.take(len)?.to_vec()))
            }
            _ => Ok(Content::Value(self.object()?)),
        }
    }

    /// Reads one object, counting nesting so a very deep or hostile stream fails instead of exhausting the stack.
    fn object(&mut self) -> Result<Value> {
        if self.depth >= MAX_DEPTH {
            return Err(SerError::TooDeep(self.pos));
        }
        self.depth += 1;
        let result = self.nested_object();
        self.depth -= 1;
        result
    }

    fn nested_object(&mut self) -> Result<Value> {
        let start = self.pos;
        let tc = self.u8()?;
        match tc {
            TC_NULL => Ok(Value::Null),
            TC_REFERENCE => {
                let raw = self.i32()? as u32;
                let idx = self.base
                    + raw
                        .checked_sub(BASE_HANDLE)
                        .ok_or(SerError::BadHandle(raw))? as usize;
                if idx >= self.nodes.len() {
                    return Err(SerError::BadHandle(raw));
                }
                Ok(Value::Ref(Handle(idx)))
            }
            TC_STRING => {
                let handle = self.new_handle();
                let text = self.utf()?;
                self.nodes[handle.0] = Node::Str(text);
                Ok(Value::Ref(handle))
            }
            TC_LONGSTRING => {
                let handle = self.new_handle();
                let text = self.long_utf()?;
                self.nodes[handle.0] = Node::Str(text);
                Ok(Value::Ref(handle))
            }
            TC_CLASSDESC | TC_PROXYCLASSDESC => {
                self.pos -= 1;
                Ok(self.class_desc()?.map(Value::Ref).unwrap_or(Value::Null))
            }
            TC_CLASS => {
                let desc = self.class_desc()?;
                let handle = self.new_handle();
                self.nodes[handle.0] = Node::Class(desc);
                Ok(Value::Ref(handle))
            }
            TC_ENUM => {
                let class = self
                    .class_desc()?
                    .ok_or_else(|| SerError::Shape("enum without class".into()))?;
                let handle = self.new_handle();
                let name = self.object()?;
                let constant = self.string_of(&name).unwrap_or_default();
                self.nodes[handle.0] = Node::Enum { class, constant };
                Ok(Value::Ref(handle))
            }
            TC_ARRAY => {
                let class = self
                    .class_desc()?
                    .ok_or_else(|| SerError::Shape("array without class".into()))?;
                let handle = self.new_handle();
                let len = self.i32()?.max(0) as usize;
                let elem = match &self.nodes[class.0] {
                    Node::ClassDesc(descriptor) => {
                        descriptor.name.as_bytes().get(1).copied().unwrap_or(b'L')
                    }
                    _ => b'L',
                };
                let mut items = Vec::with_capacity(len.min(1 << 20));
                for _ in 0..len {
                    items.push(self.value_of_type(elem)?);
                }
                self.nodes[handle.0] = Node::Array { class, items };
                Ok(Value::Ref(handle))
            }
            TC_OBJECT => {
                let class = self
                    .class_desc()?
                    .ok_or_else(|| SerError::Shape("object without class".into()))?;
                let handle = self.new_handle();
                let data = self.class_data(class)?;
                self.nodes[handle.0] = Node::Object { class, data };
                Ok(Value::Ref(handle))
            }
            TC_EXCEPTION => Err(SerError::Exception),
            TC_RESET => {
                self.reset();
                self.object()
            }
            code => Err(SerError::UnexpectedTc { code, pos: start }),
        }
    }

    fn string_of(&self, value: &Value) -> Option<String> {
        match value {
            Value::Ref(handle) => match &self.nodes[handle.0] {
                Node::Str(text) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn class_desc(&mut self) -> Result<Option<Handle>> {
        let start = self.pos;
        match self.u8()? {
            TC_NULL => Ok(None),
            TC_REFERENCE => {
                self.pos -= 1;
                Ok(self.object()?.as_handle())
            }
            TC_CLASSDESC => {
                let name = self.utf()?;
                let serial_version_uid = self.i64()?;
                let handle = self.new_handle();
                let flags = self.u8()?;
                let count = self.u16()?;
                let mut fields = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    let type_code = self.u8()?;
                    let fname = self.utf()?;
                    let class_name = if type_code == b'L' || type_code == b'[' {
                        let value = self.object()?;
                        self.string_of(&value)
                    } else {
                        None
                    };
                    fields.push(FieldDesc {
                        name: fname,
                        type_code,
                        class_name,
                    });
                }
                self.skip_annotation()?;
                let super_class = self.class_desc()?;
                self.nodes[handle.0] = Node::ClassDesc(ClassDesc {
                    name,
                    serial_version_uid,
                    flags,
                    fields,
                    super_class,
                });
                Ok(Some(handle))
            }
            TC_PROXYCLASSDESC => {
                let handle = self.new_handle();
                let count = self.i32()?;
                let mut ifaces = Vec::new();
                for _ in 0..count {
                    ifaces.push(self.utf()?);
                }
                self.skip_annotation()?;
                let super_class = self.class_desc()?;
                self.nodes[handle.0] = Node::ClassDesc(ClassDesc {
                    name: format!("$Proxy[{}]", ifaces.join(",")),
                    serial_version_uid: 0,
                    flags: SC_SERIALIZABLE,
                    fields: Vec::new(),
                    super_class,
                });
                Ok(Some(handle))
            }
            code => Err(SerError::UnexpectedTc { code, pos: start }),
        }
    }

    fn skip_annotation(&mut self) -> Result<()> {
        self.annotation().map(|_| ())
    }

    fn annotation(&mut self) -> Result<Vec<Content>> {
        let mut out = Vec::new();
        loop {
            if self.peek()? == TC_ENDBLOCKDATA {
                self.pos += 1;
                return Ok(out);
            }
            out.push(self.content()?);
        }
    }

    fn class_data(&mut self, class: Handle) -> Result<Vec<ClassData>> {
        // Hierarchy from the topmost serializable superclass down to `class`.
        let mut chain = Vec::new();
        let mut cur = Some(class);
        while let Some(handle) = cur {
            match &self.nodes[handle.0] {
                Node::ClassDesc(descriptor) => {
                    chain.push(handle);
                    cur = descriptor.super_class;
                }
                _ => {
                    return Err(SerError::Shape(
                        "class chain points at non-descriptor".into(),
                    ))
                }
            }
        }
        chain.reverse();

        let mut out = Vec::with_capacity(chain.len());
        for handle in chain {
            let Node::ClassDesc(descriptor) = &self.nodes[handle.0] else {
                unreachable!()
            };
            let class_desc = descriptor.clone();
            let mut cd = ClassData {
                class_name: class_desc.name.clone(),
                fields: Vec::new(),
                annotation: Vec::new(),
            };
            if class_desc.flags & SC_EXTERNALIZABLE != 0 {
                if class_desc.flags & SC_BLOCK_DATA == 0 {
                    return Err(SerError::ExternalProtocol1(class_desc.name));
                }
                cd.annotation = self.annotation()?;
                out.push(cd);
                continue;
            }
            if class_desc.flags & SC_SERIALIZABLE != 0 {
                for field in &class_desc.fields {
                    let value = self.value_of_type(field.type_code)?;
                    cd.fields.push((field.name.clone(), value));
                }
                if class_desc.flags & SC_WRITE_METHOD != 0 {
                    cd.annotation = self.annotation()?;
                }
            }
            out.push(cd);
        }
        Ok(out)
    }

    fn value_of_type(&mut self, code: u8) -> Result<Value> {
        Ok(match code {
            b'B' => Value::Byte(self.u8()? as i8),
            b'C' => Value::Char(self.u16()?),
            b'D' => Value::Double(f64::from_bits(self.i64()? as u64)),
            b'F' => Value::Float(f32::from_bits(self.i32()? as u32)),
            b'I' => Value::Int(self.i32()?),
            b'J' => Value::Long(self.i64()?),
            b'S' => Value::Short(self.u16()? as i16),
            b'Z' => Value::Bool(self.u8()? != 0),
            b'L' | b'[' => self.object()?,
            other => {
                return Err(SerError::Shape(format!(
                    "unknown field type code {:?}",
                    other as char
                )))
            }
        })
    }
}

/// Decodes Java modified UTF-8, where NUL is `C0 80` and supplementary characters are surrogate pairs. Malformed bytes become U+FFFD.
pub(super) fn decode_modified_utf8(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            0x00..=0x7F => {
                units.push(byte as u16);
                i += 1;
            }
            0xC0..=0xDF if i + 1 < bytes.len() => {
                units.push((((byte & 0x1F) as u16) << 6) | (bytes[i + 1] & 0x3F) as u16);
                i += 2;
            }
            0xE0..=0xEF if i + 2 < bytes.len() => {
                units.push(
                    (((byte & 0x0F) as u16) << 12)
                        | (((bytes[i + 1] & 0x3F) as u16) << 6)
                        | (bytes[i + 2] & 0x3F) as u16,
                );
                i += 3;
            }
            _ => {
                units.push(0xFFFD);
                i += 1;
            }
        }
    }
    String::from_utf16_lossy(&units)
}
