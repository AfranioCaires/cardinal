//! Tests for the serialization stream decoder.

use super::parser::decode_modified_utf8;
use super::*;

#[test]
fn modified_utf8() {
    assert_eq!(decode_modified_utf8(b"abc"), "abc");
    assert_eq!(decode_modified_utf8(&[0xC3, 0xA7]), "ç");
    assert_eq!(decode_modified_utf8(&[0xC0, 0x80]), "\0");
}

#[test]
fn rejects_garbage() {
    assert!(matches!(parse(b"<?xml"), Err(SerError::BadMagic)));
}
