//! Static analysis of Cardinal diagrams and relational schemas.
//!
//! The crate answers "is this model sound?" without changing it, except for
//! [`decompose::apply_decomposition`], which turns a normalization result into logical
//! tables. It depends on `cardinal-core` for the diagram model and on `cardinal-i18n` for
//! every user-visible message, and it is used by the editor's problems panel, the
//! normalization tool and the command line.
//!
//! * [`validate`] checks a [`cardinal_core::Diagram`] against a catalog of rules
//!   (Heuser-style conceptual rules and logical schema rules) and returns [`Finding`]s.
//!   Rules can be switched off through [`Config`].
//! * [`normalize`] works on abstract relations: functional dependencies, candidate keys,
//!   normal-form detection (up to BCNF), 3NF synthesis and BCNF decomposition. It has its own
//!   small text syntax, `Table(a, b, c)` followed by `a -> b` lines.
//! * [`decompose`] connects the two: it rewrites a logical table into the relations produced
//!   by [`normalize`], fixing keys, foreign keys and lines.
//! * [`text`] holds the name helpers shared by the rest: accent folding, naive singularization,
//!   edit distance and the reserved-word list.

pub mod decompose;
pub mod normalize;
pub mod text;
pub mod validate;

pub use validate::{
    group_by_severity, repair, validate, Config, Finding, Fix, RuleId, Severity, FIELD_TYPES,
};
