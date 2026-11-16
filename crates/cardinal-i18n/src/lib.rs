//! Translations for Cardinal: catalogs compiled into the binary.
//!
//! Every user-visible string lives in `locales/<code>/<area>.toml`; `build.rs` turns
//! those files into sorted static tables at compile time, so there is no runtime file
//! access and no allocation for plain lookups. Keys are the area (file name) followed
//! by the table path, such as `core.element_kind.entity`.
//!
//! # Using it
//!
//! Code asks for text with the [`tr!`] macro, or [`tr_n!`] for a counted noun. A
//! missing key falls back to English, and a key missing from English renders as the key itself,
//! which makes holes visible in the UI without crashing. The `keys` integration test
//! scans the workspace sources and fails when a `tr!` key is absent from `locales/en`.
//!
//! The active language is a process-wide setting: call [`set_language`] once at
//! startup (typically with [`system_language`]) and again when the user changes it.
//! English is always catalog 0.
//!
//! # Examples
//!
//! ```
//! use cardinal_i18n::{set_language, tr};
//!
//! set_language("en");
//! assert_eq!(tr!("core.diagram_kind.conceptual"), "Conceptual");
//! assert_eq!(tr!("canvas.replies.one", n = 1), "1 reply");
//! ```

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

mod catalog {
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"));
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Codes of every compiled-in language, English first.
pub fn languages() -> &'static [&'static str] {
    catalog::CODES
}

/// Native display name of `code` (the `_meta.name` entry of its catalog), or `"?"` when the code is unknown.
pub fn language_name(code: &str) -> &'static str {
    index_of(code)
        .and_then(|i| lookup(i, "_meta.name"))
        .unwrap_or("?")
}

/// Name of the language `code` in the active language, such as "Inglês" for `en` while Portuguese is active.
///
/// Read from the `languages.<code>` entry of the active catalog, then of English, then the native name.
pub fn language_label(code: &str) -> &'static str {
    let key = format!("languages.{code}");
    lookup(CURRENT.load(Ordering::Relaxed), &key)
        .or_else(|| lookup(0, &key))
        .unwrap_or_else(|| language_name(code))
}

/// Name of the language `code` in English, so a search typed in English finds it whatever language is active.
pub fn english_language_name(code: &str) -> &'static str {
    lookup(0, &format!("languages.{code}")).unwrap_or_else(|| language_name(code))
}

/// Share of the English entries that the catalog of `code` translates, from 0 to 100; 0 for an unknown code.
///
/// Rounded down, so only a complete catalog reports 100.
pub fn completeness(code: &str) -> u8 {
    static SHARES: OnceLock<Vec<u8>> = OnceLock::new();
    let shares = SHARES.get_or_init(|| {
        let en = catalog::TABLES[0];
        (0..catalog::CODES.len())
            .map(|i| {
                let have = en.iter().filter(|(k, _)| lookup(i, k).is_some()).count();
                (have * 100 / en.len().max(1)) as u8
            })
            .collect()
    });
    index_of(code).map_or(0, |i| shares[i])
}

fn index_of(code: &str) -> Option<usize> {
    catalog::CODES
        .iter()
        .position(|c| c.eq_ignore_ascii_case(code))
}

/// Maps an operating-system locale to the best available catalog code.
///
/// Accepts `pt_BR.UTF-8` style names. An exact match wins, then any catalog sharing
/// the language part (`pt-PT` resolves to `pt-BR`), then `"en"`.
pub fn resolve(locale: &str) -> &'static str {
    let norm = locale.replace('_', "-");
    let norm = norm.split('.').next().unwrap_or_default();
    if let Some(i) = index_of(norm) {
        return catalog::CODES[i];
    }
    let lang = norm.split('-').next().unwrap_or_default();
    catalog::CODES
        .iter()
        .find(|c| {
            c.split('-')
                .next()
                .is_some_and(|l| l.eq_ignore_ascii_case(lang))
        })
        .copied()
        .unwrap_or("en")
}

/// Catalog code for the operating system's current locale, via [`resolve`].
pub fn system_language() -> &'static str {
    resolve(&sys_locale::get_locale().unwrap_or_default())
}

/// Selects the active language for all later lookups in the process. `code` goes through [`resolve`], so any locale string is accepted.
pub fn set_language(code: &str) {
    CURRENT.store(index_of(resolve(code)).unwrap_or(0), Ordering::Relaxed);
}

pub fn language() -> &'static str {
    catalog::CODES[CURRENT.load(Ordering::Relaxed)]
}

fn lookup(lang: usize, key: &str) -> Option<&'static str> {
    let table = catalog::TABLES.get(lang)?;
    table
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| table[i].1)
}

/// Looks `key` up in the active language, then in English, then returns `key` itself.
///
/// Placeholders such as `{name}` are returned untouched; use [`fill`] or the
/// [`tr!`] macro to substitute them.
pub fn get(key: &'static str) -> &'static str {
    lookup(CURRENT.load(Ordering::Relaxed), key)
        .or_else(|| lookup(0, key))
        .unwrap_or(key)
}

/// Whether English defines `key`. Used by tests to validate keys written in source.
pub fn has(key: &str) -> bool {
    lookup(0, key).is_some()
}

/// Replaces each `{name}` in `text` with the matching argument.
///
/// Unknown placeholders stay as written and unused arguments are ignored.
pub fn fill(text: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = text.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// Picks `key_one` when `count == 1` and `key_other` otherwise, then fills `{n}`. Only the one/other split is modeled, which suffices for the shipped languages.
pub fn plural(key_one: &'static str, key_other: &'static str, count: i64) -> String {
    let text = if count == 1 {
        get(key_one)
    } else {
        get(key_other)
    };
    fill(text, &[("n", &count)])
}

/// Translates a literal key, optionally filling `{name}` placeholders from `name = value` pairs.
///
/// Without arguments it returns a `&'static str`; with arguments it returns an
/// owned `String`. The key must be a string literal so the `keys` test can find it.
///
/// # Examples
///
/// ```
/// use cardinal_i18n::{set_language, tr};
///
/// set_language("en");
/// assert_eq!(tr!("core.element_kind.entity"), "Entity");
/// assert_eq!(tr!("canvas.replies.other", n = 3), "3 replies");
/// ```
#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::get($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill(
            $crate::get($key),
            &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+],
        )
    };
}

/// Translates a counted noun: expands to [`plural`] over `<key>.one` and `<key>.other`,
/// with the count available to the text as `{n}`.
///
/// # Examples
///
/// ```
/// use cardinal_i18n::{set_language, tr_n};
///
/// set_language("en");
/// assert_eq!(tr_n!("canvas.replies", 2), "2 replies");
/// ```
#[macro_export]
macro_rules! tr_n {
    ($key:literal, $n:expr) => {
        $crate::plural(concat!($key, ".one"), concat!($key, ".other"), ($n) as i64)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_resolve_to_a_catalog() {
        assert_eq!(resolve("pt_BR.UTF-8"), "pt-BR");
        assert_eq!(resolve("pt-PT"), "pt-BR");
        assert_eq!(resolve("en-US"), "en");
        assert_eq!(resolve("xx"), "en");
    }

    #[test]
    fn tables_are_sorted_for_binary_search() {
        for table in catalog::TABLES {
            assert!(table.windows(2).all(|w| w[0].0 < w[1].0));
        }
    }

    #[test]
    fn every_language_has_every_english_key() {
        let en = catalog::TABLES[0];
        for (code, table) in catalog::CODES.iter().zip(catalog::TABLES) {
            let missing: Vec<&str> = en
                .iter()
                .map(|(k, _)| *k)
                .filter(|k| table.binary_search_by(|(x, _)| x.cmp(k)).is_err())
                .collect();
            assert!(missing.is_empty(), "{code} lacks {missing:?}");
        }
    }

    #[test]
    fn every_language_is_named_in_every_catalog() {
        for (i, _) in catalog::CODES.iter().enumerate() {
            for code in catalog::CODES {
                let key = format!("languages.{code}");
                assert!(
                    lookup(i, &key).is_some(),
                    "{} lacks {key}",
                    catalog::CODES[i]
                );
            }
        }
        assert_eq!(completeness("en"), 100);
        assert_eq!(completeness("xx"), 0);
        set_language("pt-BR");
        assert_eq!(language_label("en"), "Inglês");
        assert_eq!(english_language_name("pt-BR"), "Portuguese (Brazil)");
        set_language("en");
    }

    #[test]
    fn placeholders_match_english() {
        let en = catalog::TABLES[0];
        let holes = |text: &str| {
            let mut names: Vec<String> = text
                .split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}').map(|(n, _)| n.to_string()))
                .collect();
            names.sort();
            names
        };
        for (code, table) in catalog::CODES.iter().zip(catalog::TABLES) {
            for (k, text) in table.iter() {
                if let Ok(i) = en.binary_search_by(|(x, _)| x.cmp(k)) {
                    assert_eq!(holes(text), holes(en[i].1), "{code}: {k}");
                }
            }
        }
    }

    #[test]
    fn fill_and_plural() {
        assert_eq!(fill("{a} and {b}", &[("a", &1), ("b", &"x")]), "1 and x");
        set_language("en");
        assert_eq!(get("missing.key.for.test"), "missing.key.for.test");
    }
}
