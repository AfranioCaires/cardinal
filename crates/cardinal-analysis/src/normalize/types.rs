//! Shared types of the normalization algorithms.
//!
//! Attribute sets are [`Attrs`] (ordered, so results are deterministic), dependencies are [`Fd`], and every
//! fallible function returns [`NormalizeError`]. [`DEFAULT_LIMIT`] bounds the exponential searches.

use std::collections::BTreeSet;
use std::fmt;

use super::syntax::format_fd;
use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A set of attribute names, ordered so that results are deterministic.
pub type Attrs = BTreeSet<String>;

/// A functional dependency `lhs -> rhs`. The right side may hold several attributes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Fd {
    pub lhs: Attrs,
    pub rhs: Attrs,
}

impl Fd {
    /// Builds a dependency from attribute names.
    pub fn new<'a>(
        lhs: impl IntoIterator<Item = &'a str>,
        rhs: impl IntoIterator<Item = &'a str>,
    ) -> Fd {
        Fd {
            lhs: lhs.into_iter().map(str::to_string).collect(),
            rhs: rhs.into_iter().map(str::to_string).collect(),
        }
    }
    /// True when the right side is contained in the left, so the dependency holds in every relation.
    pub fn is_trivial(&self) -> bool {
        self.rhs.is_subset(&self.lhs)
    }
}

impl fmt::Display for Fd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&format_fd(self))
    }
}

/// Why a normalization request failed. Messages are localized.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum NormalizeError {
    /// The search needed more than `limit` steps; raise the limit or simplify the dependencies.
    #[error("{}", tr!("analysis.normalize.limit_exceeded", limit = .limit))]
    LimitExceeded { limit: usize },
    /// A dependency mentions an attribute that is not in the relation.
    #[error("{}", tr!("analysis.normalize.unknown_attribute", fd = .fd, attr = .attr))]
    UnknownAttribute { fd: String, attr: String },
    #[error("{}", tr!("analysis.normalize.no_attributes"))]
    NoAttributes,
    /// Text syntax error; `line` counts from 1.
    #[error("{}", tr!("analysis.normalize.parse_error", line = .line, message = .message))]
    Parse { line: usize, message: String },
}

/// Default cap on subset-enumeration steps for the `_with_limit` functions.
pub const DEFAULT_LIMIT: usize = 200_000;

/// A normal form, ordered from weakest to strongest. Serialized as `1fn`, `2fn`, `3fn` and `fnbc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NormalForm {
    #[serde(rename = "1fn")]
    First,
    #[serde(rename = "2fn")]
    Second,
    #[serde(rename = "3fn")]
    Third,
    #[serde(rename = "fnbc")]
    Bcnf,
}

impl NormalForm {
    /// Localized display name of the form.
    pub fn label(self) -> &'static str {
        match self {
            NormalForm::First => tr!("analysis.normalize.nf_first"),
            NormalForm::Second => tr!("analysis.normalize.nf_second"),
            NormalForm::Third => tr!("analysis.normalize.nf_third"),
            NormalForm::Bcnf => tr!("analysis.normalize.nf_bcnf"),
        }
    }
}

/// A dependency that prevents a relation from reaching a normal form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Violation {
    pub fd: Fd,
    /// The form this dependency violates.
    pub breaks: NormalForm,
    /// Localized sentence explaining why, for display.
    pub explanation: String,
}

/// Result of [`normal_form`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NormalFormReport {
    /// The strongest form among first, second, third and BCNF that the relation satisfies. Attributes are assumed atomic, so it is at least first.
    pub highest: NormalForm,
    pub candidate_keys: Vec<Attrs>,
    /// Attributes that belong to at least one candidate key.
    pub prime: Attrs,
    /// Partial-dependency (2NF) violations first, then transitive (3NF), then BCNF.
    pub violations: Vec<Violation>,
}

/// A relation scheme produced by a decomposition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    pub attrs: Attrs,
    /// One chosen key of the relation, used as its primary key.
    pub key: Attrs,
    /// The dependencies of the cover that fall entirely inside `attrs`.
    pub fds: Vec<Fd>,
}

/// Result of [`decompose_bcnf`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BcnfDecomposition {
    pub relations: Vec<Relation>,
    /// Dependencies of the minimal cover that no single relation enforces. BCNF decomposition cannot always preserve all of them.
    pub lost: Vec<Fd>,
}

pub(super) fn s(attrs: &Attrs) -> String {
    let v: Vec<&str> = attrs.iter().map(String::as_str).collect();
    match v.len() {
        0 => "{}".into(),
        1 => v[0].to_string(),
        _ => format!("{{{}}}", v.join(", ")),
    }
}
