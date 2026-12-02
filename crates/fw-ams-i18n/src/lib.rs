//! UI language of fw-ams: German (the original) and English.
//!
//! Texts stay next to the code that uses them, as a German/English pair:
//! [`tr`] for plain strings and [`tr!`] for `format!` templates. The language is process wide
//! ([`set`]); the app sets it from the settings, the service gets it from the app through the
//! pipe. Tests can pin a language for their own thread with [`with_lang`], so parallel tests
//! do not influence each other.

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};
use ts_rs::TS;

/// A language fw-ams has texts for
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Lang {
    #[default]
    De,
    En,
}

impl Lang {
    /// BCP 47 tag for number and date formatting
    pub fn tag(self) -> &'static str {
        match self {
            Lang::De => "de-DE",
            Lang::En => "en-US",
        }
    }

    /// Language for a locale like "de-AT", "en_GB.UTF-8" or "fr-FR"; everything that is not
    /// German gets English
    pub fn from_locale(locale: &str) -> Lang {
        let primary = locale
            .split(['-', '_', '.'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if primary == "de" {
            Lang::De
        } else {
            Lang::En
        }
    }

    /// Language of the operating system (user interface locale)
    pub fn system() -> Lang {
        sys_locale::get_locale()
            .map(|l| Lang::from_locale(&l))
            .unwrap_or(Lang::En)
    }
}

/// User choice in the settings
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LanguageSetting {
    /// Follow the operating system
    #[default]
    System,
    De,
    En,
}

impl LanguageSetting {
    pub fn resolve(self) -> Lang {
        match self {
            LanguageSetting::System => Lang::system(),
            LanguageSetting::De => Lang::De,
            LanguageSetting::En => Lang::En,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static OVERRIDE: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// Set the language for the whole process
pub fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

/// Current language (a [`with_lang`] override of this thread wins)
pub fn lang() -> Lang {
    OVERRIDE
        .with(Cell::get)
        .unwrap_or(match LANG.load(Ordering::Relaxed) {
            1 => Lang::En,
            _ => Lang::De,
        })
}

/// Run `f` with `lang` on this thread only (for tests)
pub fn with_lang<T>(lang: Lang, f: impl FnOnce() -> T) -> T {
    let before = OVERRIDE.with(|o| o.replace(Some(lang)));
    let out = f();
    OVERRIDE.with(|o| o.set(before));
    out
}

/// The text in the current language
pub fn tr(de: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::De => de,
        Lang::En => en,
    }
}

/// `format!` with a German and an English template and the same arguments:
/// `tr!("Noch {} %", "{} % left", soc)`
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(,)?) => {
        match $crate::lang() {
            $crate::Lang::De => format!($de),
            $crate::Lang::En => format!($en),
        }
    };
    ($de:literal, $en:literal, $($arg:tt)*) => {
        match $crate::lang() {
            $crate::Lang::De => format!($de, $($arg)*),
            $crate::Lang::En => format!($en, $($arg)*),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_mapping() {
        assert_eq!(Lang::from_locale("de-DE"), Lang::De);
        assert_eq!(Lang::from_locale("de_AT.UTF-8"), Lang::De);
        assert_eq!(Lang::from_locale("DE"), Lang::De);
        assert_eq!(Lang::from_locale("en-GB"), Lang::En);
        assert_eq!(Lang::from_locale("fr-FR"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }

    #[test]
    fn thread_override_and_macro() {
        let n = 3;
        assert_eq!(
            with_lang(Lang::En, || tr!("{n} Karten", "{n} cards")),
            "3 cards"
        );
        assert_eq!(
            with_lang(Lang::De, || tr!("{} Karten", "{} cards", n)),
            "3 Karten"
        );
        assert_eq!(with_lang(Lang::En, || tr("Akku", "Battery")), "Battery");
        assert_eq!(with_lang(Lang::En, || tr!("Akku", "Battery")), "Battery");
    }
}
