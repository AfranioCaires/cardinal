//! Syntax tree of the text format, produced by [`super`] and consumed by `build`.
//!
//! Names keep their source position for error reporting. Nothing here is resolved: references between
//! declarations are still plain names.

use cardinal_core::{Card, Color, DiagramKind};

/// A 1-based source position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pos {
    pub line: usize,
    pub col: usize,
}

/// A name as written (word or string) with where it appeared, so the builder can report errors at it.
#[derive(Clone, Debug)]
pub(crate) struct Name {
    pub text: String,
    pub pos: Pos,
}

/// The `note` and `description` clauses of a declaration. `None` when absent.
#[derive(Clone, Debug, Default)]
pub(crate) struct Clauses {
    pub notes: Option<String>,
    pub dictionary: Option<String>,
}

/// An attribute declaration, possibly with nested sub-attributes.
#[derive(Clone, Debug)]
pub(crate) struct AttrDecl {
    pub name: Name,
    pub identifier: bool,
    pub optional: bool,
    /// `(min, max)` of a multivalued attribute, as written. `None` for a single-valued one.
    pub card: Option<(String, String)>,
    pub ty: Option<String>,
    pub clauses: Clauses,
    pub children: Vec<AttrDecl>,
}

/// One participant of a relationship.
#[derive(Clone, Debug)]
pub(crate) struct LegDecl {
    pub entity: Name,
    pub card: Card,
    pub role: Option<String>,
}

/// A reference to a table field, by name or by position (`#n`, used when names are ambiguous).
#[derive(Clone, Debug)]
pub(crate) enum ColRef {
    Name(Name),
    Index(usize),
}

/// Kind of table constraint line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConsKind {
    Pk,
    Unique,
    Fk,
}

/// What a foreign key says about its diagram line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LineSpec {
    Default,
    NoLine,
    Cards(Card, Card),
}

/// A `pk`, `unique` or `fk` line in a table block.
#[derive(Clone, Debug)]
pub(crate) struct ConsDecl {
    pub kind: ConsKind,
    pub cols: Vec<ColRef>,
    /// Referenced table and, when listed, its columns. Only for `fk`.
    pub target: Option<(Name, Option<Vec<ColRef>>)>,
    pub on_delete: Option<String>,
    pub on_update: Option<String>,
    pub name: Option<String>,
    pub line: LineSpec,
}

/// A field line in a table block.
#[derive(Clone, Debug)]
pub(crate) struct FieldDecl {
    pub name: Name,
    pub ty: Option<String>,
    pub pk: bool,
    pub fk: bool,
    pub unique: bool,
    pub separator: bool,
    pub complement: Option<String>,
    pub clauses: Clauses,
}

/// A top-level declaration.
#[derive(Clone, Debug)]
pub(crate) enum Decl {
    Entity {
        name: Name,
        assoc: bool,
        legs: Vec<LegDecl>,
        relationship_label: Option<String>,
        clauses: Clauses,
        attrs: Vec<AttrDecl>,
    },
    Rel {
        name: Name,
        legs: Vec<LegDecl>,
        clauses: Clauses,
        attrs: Vec<AttrDecl>,
    },
    Tri {
        union: bool,
        general: Option<Name>,
        total: bool,
        exclusive: bool,
        label: Option<String>,
        clauses: Clauses,
        children: Vec<Name>,
    },
    Attr(AttrDecl),
    Text {
        text: String,
        title: Option<String>,
        clauses: Clauses,
    },
    Legend {
        title: String,
        items: Vec<(String, Option<Color>)>,
        clauses: Clauses,
    },
    Table {
        name: Name,
        clauses: Clauses,
        fields: Vec<FieldDecl>,
        cons: Option<Vec<ConsDecl>>,
        exact: bool,
    },
    Link {
        a: Name,
        b: Name,
        cards: Option<(Card, Card)>,
    },
}

impl Decl {
    /// True for declarations that only exist in logical models (`table`, `link`).
    pub fn is_logical(&self) -> bool {
        matches!(self, Decl::Table { .. } | Decl::Link { .. })
    }
    /// True for declarations that only exist in conceptual models. Text notes and legends belong to both.
    pub fn is_conceptual(&self) -> bool {
        !self.is_logical() && !matches!(self, Decl::Text { .. } | Decl::Legend { .. })
    }
}

/// The optional `model` line.
#[derive(Clone, Debug, Default)]
pub(crate) struct Header {
    pub kind: Option<(DiagramKind, Pos)>,
    pub name: Option<String>,
    pub author: Option<String>,
    pub notes: Option<String>,
}

/// The parsed document: header plus declarations in source order, each with its position.
#[derive(Clone, Debug, Default)]
pub(crate) struct Model {
    pub header: Header,
    pub decls: Vec<(Decl, Pos)>,
}
