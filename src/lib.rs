//! # Enums for Rust Laravel
//!
//! Label, option, lookup and presentation helpers for field-less Rust enums, with labels that
//! follow the request's locale. Derive [`Helpers`] next to Serde (and Laravel's `Enum` when the
//! enum is a model column):
//!
//! ```
//! use enums_for_rust_laravel::Helpers;
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
//! #[serde(rename_all = "snake_case")]
//! pub enum OrderStatus {
//!     Pending,
//!     #[helpers(color = "success")]
//!     Shipped,
//! }
//!
//! assert_eq!(OrderStatus::Shipped.value().to_string(), "shipped");
//! assert_eq!(OrderStatus::Shipped.label(), "Shipped");
//! assert_eq!(OrderStatus::names(), vec!["Pending", "Shipped"]);
//! assert_eq!(OrderStatus::try_from_name("Pending"), Some(OrderStatus::Pending));
//! assert_eq!(OrderStatus::Shipped.presentation().color, Some("success"));
//! ```
//!
//! A case's **value** is its Serde name, which is also what Laravel's `Enum` derive stores in
//! the database, so labels, options and columns always agree. `#[helpers(value = ..)]` sets
//! another value (a string or an integer).
//!
//! A case's **label** is, in order:
//!
//! 1. with `#[helpers(translated_labels)]`, the line `<group>.<value>` in the current locale,
//!    then the fallback locale (the group defaults to `enums.<snake_case_name>`);
//! 2. the value's headline (`in_progress` reads `In Progress`), translated when the application
//!    has a line keyed by that headline in the current locale's `<locale>.json` file (as in
//!    Laravel, JSON lines don't fall back to another locale);
//! 3. the headline itself.
//!
//! Translations come from the package toolkit's translator, so the application registers its
//! language files once with `package_toolkit_for_rust_laravel::translation::register_app`.

use std::fmt;

use package_toolkit_for_rust_laravel::{locale, translation};
use serde::{Serialize, Serializer};

pub use enums_for_rust_laravel_macros::Helpers;

/// A case's value: its Serde name, or the `#[helpers(value = ..)]` it was given.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EnumValue {
    /// A string value, such as `in_progress`.
    String(String),
    /// An integer value.
    Int(i64),
}

impl fmt::Display for EnumValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(value) => formatter.write_str(value),
            Self::Int(value) => write!(formatter, "{value}"),
        }
    }
}

impl Serialize for EnumValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::String(value) => serializer.serialize_str(value),
            Self::Int(value) => serializer.serialize_i64(*value),
        }
    }
}

impl From<&str> for EnumValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for EnumValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<i64> for EnumValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl PartialEq<&str> for EnumValue {
    fn eq(&self, other: &&str) -> bool {
        matches!(self, Self::String(value) if value == other)
    }
}

impl PartialEq<i64> for EnumValue {
    fn eq(&self, other: &i64) -> bool {
        matches!(self, Self::Int(value) if value == other)
    }
}

/// A case as a select option: `{value, label, name}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnumOption {
    /// The case's value.
    pub value: EnumValue,
    /// The case's label, in the current locale.
    pub label: String,
    /// The variant's name.
    pub name: &'static str,
}

/// A case for a badge or status chip: `{value, label, color}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnumPresentation {
    /// The case's value.
    pub value: EnumValue,
    /// The case's label, in the current locale.
    pub label: String,
    /// The case's colour, from `#[helpers(color = "..")]`, or `None`.
    pub color: Option<&'static str>,
}

/// Why a lookup failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EnumError {
    /// No case has this name.
    #[error("No case named [{name}] exists on enum [{enum_name}].")]
    NameNotFound {
        /// The enum's short type name.
        enum_name: &'static str,
        /// The name looked up.
        name: String,
    },

    /// No case has this label.
    #[error("No case labelled [{label}] exists on enum [{enum_name}].")]
    LabelNotFound {
        /// The enum's short type name.
        enum_name: &'static str,
        /// The label looked up.
        label: String,
    },

    /// The enum doesn't read its labels from translations.
    #[error("Enum [{enum_name}] doesn't use #[helpers(translated_labels)].")]
    LabelsNotTranslated {
        /// The enum's short type name.
        enum_name: &'static str,
    },
}

/// Helpers for a field-less enum. Derive it with `#[derive(Helpers)]`.
pub trait Helpers: Sized + Clone + Serialize + 'static {
    /// Every case, in declaration order.
    const CASES: &'static [Self];

    /// The translation group labels are read from, if any.
    const LABEL_GROUP: Option<&'static str>;

    /// The variant's name, such as `InProgress`.
    fn name(&self) -> &'static str;

    /// The case's colour, from `#[helpers(color = "..")]`.
    fn color(&self) -> Option<&'static str>;

    /// The `#[helpers(value = ..)]` of the case, if it has one.
    #[doc(hidden)]
    fn custom_value(&self) -> Option<EnumValue> {
        None
    }

    /// The `#[helpers(label_with = ..)]` label of the case, if the enum has one.
    #[doc(hidden)]
    fn custom_label(&self) -> Option<String> {
        None
    }

    /// The case's value: `#[helpers(value = ..)]`, otherwise its Serde name.
    fn value(&self) -> EnumValue {
        if let Some(value) = self.custom_value() {
            return value;
        }
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(value)) => EnumValue::String(value),
            Ok(serde_json::Value::Number(number)) => number
                .as_i64()
                .map_or_else(|| EnumValue::String(number.to_string()), EnumValue::Int),
            _ => EnumValue::String(self.name().to_owned()),
        }
    }

    /// The case's label in the current locale.
    fn label(&self) -> String {
        if let Some(label) = self.custom_label() {
            return label;
        }

        let value = self.value();

        if let Some(group) = Self::LABEL_GROUP
            && let Some(line) = translated_line(&format!("{group}.{value}"))
        {
            return line;
        }

        let headline = match &value {
            EnumValue::Int(number) => number.to_string(),
            EnumValue::String(text) => headline(text),
        };

        translated_line(&headline).unwrap_or(headline)
    }

    /// The case as a select option.
    fn option(&self) -> EnumOption {
        EnumOption {
            value: self.value(),
            label: self.label(),
            name: self.name(),
        }
    }

    /// The case as a `{value, label, color}` presentation.
    fn presentation(&self) -> EnumPresentation {
        EnumPresentation {
            value: self.value(),
            label: self.label(),
            color: self.color(),
        }
    }

    /// Every case, in declaration order.
    fn cases() -> &'static [Self] {
        Self::CASES
    }

    /// The number of cases.
    fn count() -> usize {
        Self::CASES.len()
    }

    /// A random case, or `None` for an enum without cases.
    fn random() -> Option<Self> {
        if Self::CASES.is_empty() {
            return None;
        }
        Self::CASES.get(rand::random_range(0..Self::CASES.len())).cloned()
    }

    /// Every case's value.
    fn values() -> Vec<EnumValue> {
        Self::CASES.iter().map(Self::value).collect()
    }

    /// Every variant's name.
    fn names() -> Vec<&'static str> {
        Self::CASES.iter().map(Self::name).collect()
    }

    /// Every case's label, in the current locale.
    fn labels() -> Vec<String> {
        Self::CASES.iter().map(Self::label).collect()
    }

    /// Every case as a select option.
    fn options() -> Vec<EnumOption> {
        Self::CASES.iter().map(Self::option).collect()
    }

    /// Every case as a presentation.
    fn presentations() -> Vec<EnumPresentation> {
        Self::CASES.iter().map(Self::presentation).collect()
    }

    /// A `value → label` map, in declaration order, ready for a `<select>` or a JSON response.
    fn to_options() -> serde_json::Map<String, serde_json::Value> {
        Self::CASES
            .iter()
            .map(|case| (case.value().to_string(), serde_json::Value::String(case.label())))
            .collect()
    }

    /// The case named `name`.
    fn from_name(name: &str) -> Result<Self, EnumError> {
        Self::try_from_name(name).ok_or_else(|| EnumError::NameNotFound {
            enum_name: short_type_name::<Self>(),
            name: name.to_owned(),
        })
    }

    /// The case named `name`, or `None`.
    fn try_from_name(name: &str) -> Option<Self> {
        Self::CASES.iter().find(|case| case.name() == name).cloned()
    }

    /// The first declared case whose label (in the current locale) is `label`.
    fn from_label(label: &str) -> Result<Self, EnumError> {
        Self::try_from_label(label).ok_or_else(|| EnumError::LabelNotFound {
            enum_name: short_type_name::<Self>(),
            label: label.to_owned(),
        })
    }

    /// The first declared case whose label (in the current locale) is `label`, or `None`.
    fn try_from_label(label: &str) -> Option<Self> {
        Self::CASES.iter().find(|case| case.label() == label).cloned()
    }

    /// The case whose value is `value`, or `None`.
    fn try_from_value(value: impl Into<EnumValue>) -> Option<Self> {
        let value = value.into();
        Self::CASES.iter().find(|case| case.value() == value).cloned()
    }

    /// Whether a case is named `name`.
    fn has_name(name: &str) -> bool {
        Self::try_from_name(name).is_some()
    }

    /// Whether a case has the value `value` (strictly: `"5"` is not `5`).
    fn has_value(value: impl Into<EnumValue>) -> bool {
        Self::try_from_value(value).is_some()
    }

    /// Whether the case is one of `cases`.
    fn is_in(&self, cases: &[Self]) -> bool
    where
        Self: PartialEq,
    {
        cases.contains(self)
    }

    /// The cases whose `<group>.<value>` line is missing in exactly `locale` (the current one
    /// when `None`), in declaration order. A line only in the fallback locale still counts as
    /// missing, and so does a value holding a `.`, which can never match a key.
    fn untranslated(locale: Option<&str>) -> Result<Vec<Self>, EnumError> {
        let Some(group) = Self::LABEL_GROUP else {
            return Err(EnumError::LabelsNotTranslated {
                enum_name: short_type_name::<Self>(),
            });
        };
        let locale = locale.map_or_else(locale::current, str::to_owned);

        Ok(Self::CASES
            .iter()
            .filter(|case| {
                let value = case.value().to_string();
                value.contains('.') || !translation::has_for_locale(&format!("{group}.{value}"), &locale)
            })
            .cloned()
            .collect())
    }
}

/// The line for `key` in the current locale, as the PHP twin's translator `get` reads it: a group
/// line falls back to the fallback locale, a JSON line (the headline) never does.
fn translated_line(key: &str) -> Option<String> {
    translation::get_in(&locale::current(), key)
}

fn short_type_name<T>() -> &'static str {
    let full = std::any::type_name::<T>();
    full.rsplit("::").next().unwrap_or(full)
}

/// The headline of a value, as the PHP twin's labels read it: Laravel's `Str::headline()`, with
/// any part that is exactly `0` kept (`level-0` is `Level 0`, not `Level`).
///
/// ```
/// use enums_for_rust_laravel::headline;
///
/// assert_eq!(headline("in_progress"), "In Progress");
/// assert_eq!(headline("inProgress"), "In Progress");
/// assert_eq!(headline("level-0"), "Level 0");
/// ```
pub fn headline(value: &str) -> String {
    const ZERO: char = '\u{E000}';

    if value.contains(ZERO) {
        return laravel_headline(value);
    }

    laravel_headline(&value.replace('0', &ZERO.to_string())).replace(ZERO, "0")
}

/// Laravel's `Str::headline()`.
fn laravel_headline(value: &str) -> String {
    let parts: Vec<&str> = value
        .split(char::is_whitespace)
        .filter(|part| !part.is_empty())
        .collect();

    let parts: Vec<String> = if parts.len() > 1 {
        parts.iter().map(|part| title(part)).collect()
    } else {
        ucsplit(&parts.join("_")).iter().map(|part| title(part)).collect()
    };

    parts
        .join("_")
        .replace(['-', ' '], "_")
        .split('_')
        .filter(|part| !part.is_empty() && *part != "0")
        .collect::<Vec<_>>()
        .join(" ")
}

/// Laravel's `Str::ucsplit()`: splits before every upper-case letter (`\p{Lu}`).
fn ucsplit(value: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for character in value.chars() {
        if is_upper_case_letter(character) || parts.is_empty() {
            parts.push(String::new());
        }
        if let Some(last) = parts.last_mut() {
            last.push(character);
        }
    }
    parts.retain(|part| !part.is_empty());
    parts
}

/// General category `Lu`. Rust's `is_uppercase` is the wider `Uppercase` property, which adds
/// `Other_Uppercase`: Roman numerals (`Ⅷ`) and circled and squared letters (`Ⓐ`), which PCRE's
/// `\p{Lu}` (and so `Str::ucsplit`) doesn't split before.
fn is_upper_case_letter(character: char) -> bool {
    character.is_uppercase()
        && !matches!(
            character,
            '\u{2160}'..='\u{216F}'
                | '\u{24B6}'..='\u{24CF}'
                | '\u{1F130}'..='\u{1F149}'
                | '\u{1F150}'..='\u{1F169}'
                | '\u{1F170}'..='\u{1F189}'
        )
}

/// PHP's `mb_convert_case($value, MB_CASE_TITLE)`: a cased letter that follows no other cased
/// letter goes to title case, the other cased letters to lower case. Case-ignorable characters
/// (`'`, `.`, `:`, combining marks, …) neither start nor end a word; anything else (digits, `-`,
/// spaces) ends one. A capital sigma that ends a word lower-cases to the final form `ς`, as in PHP.
fn title(value: &str) -> String {
    let characters: Vec<char> = value.chars().collect();
    let mut result = String::with_capacity(value.len());
    let mut in_word = false;

    for (index, &character) in characters.iter().enumerate() {
        if is_case_ignorable(character) {
            // Mapped like any other character, but it doesn't start or end a word: the combining
            // iota subscript (U+0345) is both, and title-cases to a capital iota outside a word.
            if in_word {
                result.extend(character.to_lowercase());
            } else {
                result.push_str(&title_case(character));
            }
        } else if is_cased(character) {
            if !in_word {
                result.push_str(&title_case(character));
            } else if character == 'Σ' {
                result.push(if ends_word(characters.get(index + 1..).unwrap_or_default()) {
                    'ς'
                } else {
                    'σ'
                });
            } else {
                result.extend(character.to_lowercase());
            }
            in_word = true;
        } else {
            result.push(character);
            in_word = false;
        }
    }

    result
}

/// Unicode's `Final_Sigma` look-ahead: no cased letter follows, case-ignorable characters aside.
fn ends_word(rest: &[char]) -> bool {
    !rest
        .iter()
        .find(|character| !is_case_ignorable(**character))
        .is_some_and(|character| is_cased(*character))
}

fn is_cased(character: char) -> bool {
    character.is_lowercase()
        || character.is_uppercase()
        || matches!(character, 'ǅ' | 'ǈ' | 'ǋ' | 'ǲ' | '\u{1F88}'..='\u{1F8F}' | '\u{1F98}'..='\u{1F9F}' | '\u{1FA8}'..='\u{1FAF}' | 'ᾼ' | 'ῌ' | 'ῼ')
}

/// Unicode's `Case_Ignorable` characters that can appear in enum values: the apostrophe and
/// mid-word punctuation, modifier letters and symbols, combining marks and format characters.
fn is_case_ignorable(character: char) -> bool {
    matches!(
        character,
        '\'' | '.' | ':' | '^' | '`' | '\u{00A8}' | '\u{00AD}' | '\u{00AF}' | '\u{00B4}' | '\u{00B7}' | '\u{00B8}'
            | '\u{02B0}'..='\u{036F}'
            | '\u{2018}' | '\u{2019}' | '\u{2024}' | '\u{2027}'
            | '\u{200B}'..='\u{200F}'
            | '\u{FE13}' | '\u{FE52}' | '\u{FE55}' | '\u{FF07}' | '\u{FF0E}' | '\u{FF1A}'
    )
}

/// The title-case form of a character (Rust's standard library only has upper and lower case):
/// Unicode's title-case mappings wherever they differ from upper case.
fn title_case(character: char) -> String {
    let title = match character {
        'ǆ' | 'ǅ' | 'Ǆ' => "ǅ",
        'ǉ' | 'ǈ' | 'Ǉ' => "ǈ",
        'ǌ' | 'ǋ' | 'Ǌ' => "ǋ",
        'ǳ' | 'ǲ' | 'Ǳ' => "ǲ",
        'ß' => "Ss",
        'ﬀ' => "Ff",
        'ﬁ' => "Fi",
        'ﬂ' => "Fl",
        'ﬃ' => "Ffi",
        'ﬄ' => "Ffl",
        'ﬅ' | 'ﬆ' => "St",
        // Armenian ligatures: a capital and a small letter.
        'և' => "Եւ",
        'ﬓ' => "Մն",
        'ﬔ' => "Մե",
        'ﬕ' => "Մի",
        'ﬖ' => "Վն",
        'ﬗ' => "Մխ",
        // Greek letters with an iota subscript keep it (prosgegrammeni) instead of a capital iota.
        'ᾳ' | 'ᾼ' => "ᾼ",
        'ῃ' | 'ῌ' => "ῌ",
        'ῳ' | 'ῼ' => "ῼ",
        'ᾲ' => "\u{1FBA}\u{0345}",
        'ᾴ' => "\u{0386}\u{0345}",
        'ᾷ' => "\u{0391}\u{0342}\u{0345}",
        'ῂ' => "\u{1FCA}\u{0345}",
        'ῄ' => "\u{0389}\u{0345}",
        'ῇ' => "\u{0397}\u{0342}\u{0345}",
        'ῲ' => "\u{1FFA}\u{0345}",
        'ῴ' => "\u{038F}\u{0345}",
        'ῷ' => "\u{03A9}\u{0342}\u{0345}",
        // ᾀ..ᾯ: the small forms title-case to their `ᾈ`-style forms (bit 3 set), which map to themselves.
        '\u{1F80}'..='\u{1FAF}' => {
            return char::from_u32(u32::from(character) | 0x08).map_or_else(String::new, String::from);
        }
        // Georgian has no title case: a letter keeps its form.
        '\u{10D0}'..='\u{10FA}' | '\u{10FD}'..='\u{10FF}' => return character.to_string(),
        _ => return character.to_uppercase().collect(),
    };
    title.to_owned()
}
