//! Languages: English (the text written in the code), Italian, Spanish, Portuguese (Brazil) and French.
//!
//! Every visible text is written once, in English, as `t("...")` (or `tr!("... {} ...", x)` when it has
//! values in it). The English text is the key: a language looks it up in its table and falls back to
//! English when it is missing. A test reads the sources and checks that every text used has a translation
//! in every language, so a forgotten one cannot ship.
//!
//! Values go where `{}` stands, in order; a translation that needs another order writes `{1}`, `{0}`.

/// A text with values in it: `tr!("Added {} to {}.", name, tab)`.
#[macro_export]
macro_rules! tr {
    ($key:literal $(, $arg:expr)* $(,)?) => {
        $crate::i18n::tf($key, &[$(&$arg as &dyn ::std::fmt::Display),*])
    };
}

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

mod it;
mod es;
mod pt;
mod fr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    It,
    Es,
    Pt,
    Fr,
}

/// In the order of the flag menu.
pub const LANGS: [Lang; 5] = [Lang::En, Lang::It, Lang::Es, Lang::Pt, Lang::Fr];

impl Lang {
    /// What is saved in the settings.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
            Lang::Es => "es",
            Lang::Pt => "pt",
            Lang::Fr => "fr",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        LANGS.iter().copied().find(|l| l.code().eq_ignore_ascii_case(code.trim()))
    }

    /// The language's own name, for the tooltip of its flag.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::It => "Italiano",
            Lang::Es => "Espa\u{f1}ol",
            Lang::Pt => "Portugu\u{ea}s (Brasil)",
            Lang::Fr => "Fran\u{e7}ais",
        }
    }

    /// From a Windows language id (LANGID): the low ten bits are the language, the rest the region.
    pub fn from_langid(id: u16) -> Lang {
        match id & 0x3FF {
            0x10 => Lang::It,
            0x0A => Lang::Es,
            0x16 => Lang::Pt,
            0x0C => Lang::Fr,
            _ => Lang::En,
        }
    }

    fn index(self) -> u8 {
        LANGS.iter().position(|l| *l == self).unwrap_or(0) as u8
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    LANGS.get(CURRENT.load(Ordering::Relaxed) as usize).copied().unwrap_or(Lang::En)
}

pub fn set_lang(l: Lang) {
    CURRENT.store(l.index(), Ordering::Relaxed);
}

type Table = HashMap<&'static str, &'static str>;

fn table(l: Lang) -> Option<&'static Table> {
    static IT: OnceLock<Table> = OnceLock::new();
    static ES: OnceLock<Table> = OnceLock::new();
    static PT: OnceLock<Table> = OnceLock::new();
    static FR: OnceLock<Table> = OnceLock::new();
    match l {
        Lang::En => None,
        Lang::It => Some(IT.get_or_init(|| it::TEXTS.iter().copied().collect())),
        Lang::Es => Some(ES.get_or_init(|| es::TEXTS.iter().copied().collect())),
        Lang::Pt => Some(PT.get_or_init(|| pt::TEXTS.iter().copied().collect())),
        Lang::Fr => Some(FR.get_or_init(|| fr::TEXTS.iter().copied().collect())),
    }
}

/// The text in a given language (English when it has no translation).
pub fn lookup(l: Lang, key: &'static str) -> &'static str {
    table(l).and_then(|t| t.get(key).copied()).unwrap_or(key)
}

/// The text in the current language.
pub fn t(key: &'static str) -> &'static str {
    lookup(lang(), key)
}

/// Put the values in the text, in a given language.
pub fn format_in(l: Lang, key: &'static str, args: &[&dyn Display]) -> String {
    fill(lookup(l, key), args)
}

/// Put the values in the text, in the current language. Used through `tr!`.
pub fn tf(key: &'static str, args: &[&dyn Display]) -> String {
    format_in(lang(), key, args)
}

fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut next = 0;
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(j) = after.find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let name = &after[..j];
        let index = if name.is_empty() {
            next += 1;
            Some(next - 1)
        } else {
            name.parse::<usize>().ok()
        };
        match index.and_then(|n| args.get(n)) {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str(&rest[i..i + j + 2]),
        }
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

/// "1 project", "3 projects": the number and the word in the right form (pass both through `t`).
pub fn count(n: usize, one: &str, many: &str) -> String {
    // French uses the singular for 0 as well
    let single = n == 1 || (n == 0 && lang() == Lang::Fr);
    format!("{} {}", n, if single { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text the code asks a translation for: `t("...")` and `tr!("...", ...)`, also when the
    /// text starts on the next line. The test code at the end of a file is left out.
    fn keys_in(source: &str) -> Vec<String> {
        let source = source.split("#[cfg(test)]").next().unwrap_or("");
        let mut found = Vec::new();
        for pat in ["t(", "tr!("] {
            let mut from = 0;
            while let Some(p) = source[from..].find(pat) {
                let at = from + p;
                from = at + pat.len();
                let before = source[..at].chars().next_back();
                if pat == "t(" && before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '!' || c == '.') {
                    continue;
                }
                let rest = source[from..].trim_start();
                let Some(body) = rest.strip_prefix('"') else { continue };
                let mut text = String::new();
                let mut chars = body.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => text.push('\n'),
                            Some('t') => text.push('\t'),
                            Some('"') => text.push('"'),
                            Some('\\') => text.push('\\'),
                            Some(o) => {
                                text.push('\\');
                                text.push(o);
                            }
                            None => {}
                        },
                        c => text.push(c),
                    }
                }
                found.push(text);
            }
        }
        found
    }

    fn all_keys() -> Vec<String> {
        let sources = [
            include_str!("lib.rs"),
            include_str!("ui.rs"),
            include_str!("ui/grid.rs"),
            include_str!("dialogs.rs"),
            include_str!("http.rs"),
            include_str!("main.rs"),
            include_str!("categories.rs"),
            include_str!("search.rs"),
            include_str!("thumbs.rs"),
            include_str!("covers.rs"),
            include_str!("libretro.rs"),
            include_str!("steamgriddb.rs"),
        ];
        let mut keys: Vec<String> = sources.iter().flat_map(|s| keys_in(s)).collect();
        keys.sort();
        keys.dedup();
        keys
    }

    #[test]
    fn the_scan_finds_the_texts() {
        let k = keys_in("a(t(\"One\"), tr!(\n  \"Two {} \\\"x\\\"\\n\", 1), set(\"No\"), format!(\"No\"))");
        assert_eq!(k, vec!["One".to_string(), "Two {} \"x\"\n".to_string()]);
    }

    #[test]
    fn every_text_is_translated() {
        let keys = all_keys();
        assert!(keys.len() > 100, "the scan found only {} texts", keys.len());
        for l in [Lang::It, Lang::Es, Lang::Pt, Lang::Fr] {
            let t = table(l).unwrap();
            let missing: Vec<&String> = keys.iter().filter(|k| !t.contains_key(k.as_str())).collect();
            assert!(missing.is_empty(), "{:?}: {} missing:\n{}", l, missing.len(), missing.iter().map(|m| format!("{:?}", m)).collect::<Vec<_>>().join("\n"));
        }
    }

    #[test]
    fn no_translation_is_left_over_or_empty() {
        let keys = all_keys();
        for l in [Lang::It, Lang::Es, Lang::Pt, Lang::Fr] {
            for (k, v) in table(l).unwrap().iter() {
                assert!(keys.iter().any(|x| x == k), "{:?}: no code uses {:?}", l, k);
                assert!(!v.trim().is_empty(), "{:?}: empty translation of {:?}", l, k);
            }
        }
    }

    #[test]
    fn translations_keep_their_values() {
        // the same number of {} and the same line breaks as the English text
        let holes = |s: &str| s.matches("{}").count() + s.matches("{0}").count() + s.matches("{1}").count() + s.matches("{2}").count() + s.matches("{3}").count();
        for l in [Lang::It, Lang::Es, Lang::Pt, Lang::Fr] {
            for (k, v) in table(l).unwrap().iter() {
                assert_eq!(holes(k), holes(v), "{:?}: values differ in {:?}", l, k);
                assert_eq!(k.matches('\n').count(), v.matches('\n').count(), "{:?}: line breaks differ in {:?}", l, k);
            }
        }
    }

    #[test]
    fn values_go_in_order_or_by_number() {
        assert_eq!(format_in(Lang::En, "Marked {} as seen.", &[&"3 projects"]), "Marked 3 projects as seen.");
        assert_eq!(fill("{1} then {0}", &[&"a", &"b"]), "b then a");
        assert_eq!(fill("{} and {}", &[&1, &2]), "1 and 2");
        assert_eq!(fill("no values {}", &[]), "no values {}");
        assert_eq!(fill("open {", &[&1]), "open {");
    }

    #[test]
    fn plurals() {
        assert_eq!(count(1, "project", "projects"), "1 project");
        assert_eq!(count(0, "project", "projects"), "0 projects");
        assert_eq!(count(2, "project", "projects"), "2 projects");
    }

    #[test]
    fn languages_from_windows() {
        assert_eq!(Lang::from_langid(0x0410), Lang::It); // it-IT
        assert_eq!(Lang::from_langid(0x0810), Lang::It); // it-CH
        assert_eq!(Lang::from_langid(0x0C0A), Lang::Es); // es-ES
        assert_eq!(Lang::from_langid(0x080A), Lang::Es); // es-MX
        assert_eq!(Lang::from_langid(0x0416), Lang::Pt); // pt-BR
        assert_eq!(Lang::from_langid(0x0816), Lang::Pt); // pt-PT
        assert_eq!(Lang::from_langid(0x040C), Lang::Fr); // fr-FR
        assert_eq!(Lang::from_langid(0x0C0C), Lang::Fr); // fr-CA
        assert_eq!(Lang::from_langid(0x0409), Lang::En);
        assert_eq!(Lang::from_langid(0x0407), Lang::En); // German: no translation, English
        assert_eq!(Lang::from_code("IT"), Some(Lang::It));
        assert_eq!(Lang::from_code(" es "), Some(Lang::Es));
        assert_eq!(Lang::from_code(""), None);
        for l in LANGS {
            assert_eq!(Lang::from_code(l.code()), Some(l));
        }
    }
}
