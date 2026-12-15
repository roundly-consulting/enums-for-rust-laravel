//! The `#[derive(Helpers)]` macro for [`enums-for-rust-laravel`](https://docs.rs/enums-for-rust-laravel).
//!
//! Use the macro through that crate, which re-exports it next to the `Helpers` trait it
//! implements.

use std::collections::HashMap;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::ext::IdentExt;
use syn::{
    Attribute, Data, DataEnum, DeriveInput, Expr, ExprLit, ExprUnary, Fields, Lit, LitStr, UnOp, parse_macro_input,
};

/// Implements `enums_for_rust_laravel::Helpers` for a field-less enum.
///
/// Enum attributes, inside `#[helpers(..)]`:
///
/// - `translated_labels`: read labels from the group `enums.<snake_case_name>`.
/// - `translated_labels = "billing::enums.order_status"`: read labels from that group.
/// - `label_with = path::to::function`: a `fn(&Self) -> String` that labels each case,
///   instead of the headline (the Rust stand-in for overriding PHP's `readable()`).
///
/// Variant attributes, inside `#[helpers(..)]`:
///
/// - `value = "in-progress"` or `value = 5`: the case's value, instead of its Serde name. Any
///   `i64` works, `i64::MIN` included.
///
/// Two cases can't share a value: it fails to compile, as a PHP enum with a duplicate value
/// fails. Cases without `value` are compared by their Serde name (`rename`, `rename_all`).
/// - `color = "success"`: the case's colour for `presentation()`.
#[proc_macro_derive(Helpers, attributes(helpers))]
pub fn derive_helpers(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input).unwrap_or_else(syn::Error::into_compile_error).into()
}

struct EnumOptions {
    group: Option<String>,
    label_with: Option<syn::Path>,
}

struct VariantOptions {
    value: Option<(Value, TokenStream2)>,
    color: Option<LitStr>,
}

/// A case's value as the macro sees it, to find two cases with the same one.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Value {
    String(String),
    Int(i64),
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::String(value) => formatter.write_str(value),
            Self::Int(value) => write!(formatter, "{value}"),
        }
    }
}

/// The enum's variants, or why `Helpers` can't be derived for `input`.
fn enum_data(input: &DeriveInput) -> syn::Result<&DataEnum> {
    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "`Helpers` can only be derived for an enum",
        ));
    };

    if !input.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "`Helpers` can't be derived for a generic enum",
        ));
    }

    Ok(data)
}

fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let data = enum_data(input)?;
    let name = &input.ident;
    let options = enum_options(&input.attrs, &name.unraw().to_string())?;
    let serde_names = serde_names(&input.attrs);
    let mut taken: HashMap<String, String> = HashMap::new();

    let mut variants = Vec::new();
    let mut names = Vec::new();
    let mut values = Vec::new();
    let mut colors = Vec::new();
    let mut any_value = false;

    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(syn::Error::new_spanned(
                variant,
                "`Helpers` needs field-less variants; store data-carrying enums as JSON instead",
            ));
        }
        let ident = &variant.ident;
        let variant_options = variant_options(&variant.attrs)?;
        variants.push(quote!(Self::#ident));
        names.push(ident.unraw().to_string());

        claim_value(
            &mut taken,
            variant,
            variant_options.value.as_ref().map(|(value, _)| value),
            &serde_names,
        )?;

        if let Some((_, value)) = &variant_options.value {
            any_value = true;
            values.push(quote!(Self::#ident => ::core::option::Option::Some(#value)));
        } else {
            values.push(quote!(Self::#ident => ::core::option::Option::None));
        }

        colors.push(if let Some(color) = &variant_options.color {
            quote!(Self::#ident => ::core::option::Option::Some(#color))
        } else {
            quote!(Self::#ident => ::core::option::Option::None)
        });
    }

    let idents = data.variants.iter().map(|variant| &variant.ident);
    let name_arms = idents.zip(&names).map(|(ident, text)| quote!(Self::#ident => #text));

    let group = if let Some(group) = &options.group {
        quote!(::core::option::Option::Some(#group))
    } else {
        quote!(::core::option::Option::None)
    };

    let custom_value = if any_value {
        quote! {
            fn custom_value(&self) -> ::core::option::Option<::enums_for_rust_laravel::EnumValue> {
                match self { #(#values,)* }
            }
        }
    } else {
        quote!()
    };

    let custom_label = match &options.label_with {
        Some(path) => quote! {
            fn custom_label(&self) -> ::core::option::Option<::std::string::String> {
                ::core::option::Option::Some(#path(self))
            }
        },
        None => quote!(),
    };

    let empty_match = if data.variants.is_empty() {
        quote!(match *self {})
    } else {
        quote!()
    };

    let name_body = if data.variants.is_empty() {
        empty_match.clone()
    } else {
        quote!(match self { #(#name_arms,)* })
    };

    let color_body = if data.variants.is_empty() {
        empty_match
    } else {
        quote!(match self { #(#colors,)* })
    };

    Ok(quote! {
        impl ::enums_for_rust_laravel::Helpers for #name {
            const CASES: &'static [Self] = &[#(#variants),*];
            const LABEL_GROUP: ::core::option::Option<&'static str> = #group;

            fn name(&self) -> &'static str {
                #name_body
            }

            fn color(&self) -> ::core::option::Option<&'static str> {
                #color_body
            }

            #custom_value
            #custom_label
        }
    })
}

fn enum_options(attributes: &[Attribute], type_name: &str) -> syn::Result<EnumOptions> {
    let mut options = EnumOptions {
        group: None,
        label_with: None,
    };

    for attribute in attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("helpers"))
    {
        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("translated_labels") {
                let group = if meta.input.peek(syn::Token![=]) {
                    let literal: LitStr = meta.value()?.parse()?;
                    let group = literal.value();
                    validate_group(&group).map_err(|message| syn::Error::new(literal.span(), message))?;
                    group
                } else {
                    format!("enums.{}", snake(type_name))
                };
                options.group = Some(group);
                Ok(())
            } else if meta.path.is_ident("label_with") {
                options.label_with = Some(meta.value()?.parse()?);
                Ok(())
            } else {
                Err(meta.error("expected `translated_labels` or `label_with`"))
            }
        })?;
    }

    Ok(options)
}

fn variant_options(attributes: &[Attribute]) -> syn::Result<VariantOptions> {
    let mut options = VariantOptions {
        value: None,
        color: None,
    };

    for attribute in attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("helpers"))
    {
        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("value") {
                let expression: Expr = meta.value()?.parse()?;
                options.value = Some(value_tokens(&expression)?);
                Ok(())
            } else if meta.path.is_ident("color") {
                options.color = Some(meta.value()?.parse()?);
                Ok(())
            } else {
                Err(meta.error("expected `value` or `color`"))
            }
        })?;
    }

    Ok(options)
}

fn value_tokens(expression: &Expr) -> syn::Result<(Value, TokenStream2)> {
    let invalid = || syn::Error::new_spanned(expression, "`value` must be a string or an integer literal");

    let (number, negative) = match expression {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text), ..
        }) => {
            return Ok((
                Value::String(text.value()),
                quote!(::enums_for_rust_laravel::EnumValue::String(::std::string::String::from(#text))),
            ));
        }
        Expr::Lit(ExprLit {
            lit: Lit::Int(number), ..
        }) => (number, false),
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_), expr, ..
        }) => match expr.as_ref() {
            Expr::Lit(ExprLit {
                lit: Lit::Int(number), ..
            }) => (number, true),
            _ => return Err(invalid()),
        },
        _ => return Err(invalid()),
    };

    // Parsed wider and negated before the range check, so `-9223372036854775808` (i64::MIN) fits.
    let magnitude: i128 = number.base10_parse()?;
    let number = i64::try_from(if negative { -magnitude } else { magnitude })
        .map_err(|_| syn::Error::new_spanned(expression, "`value` is out of range for an i64"))?;
    let tokens = if number == i64::MIN {
        quote!(::core::primitive::i64::MIN)
    } else {
        quote!(#number)
    };
    Ok((
        Value::Int(number),
        quote!(::enums_for_rust_laravel::EnumValue::Int(#tokens)),
    ))
}

/// How Serde names the enum's unit variants, which is what `value()` reads when a case has no
/// explicit value.
enum SerdeNames {
    /// Plain strings: the `rename_all` rule (`PascalCase`, Serde's default, when it has none).
    Plain(String),
    /// Not a plain string (`tag`, `content`, `untagged`): `value()` falls back to the case name.
    CaseName,
    /// Serialized through another type (`into`, `remote`, ...): unknown here.
    Unknown,
}

fn serde_names(attributes: &[Attribute]) -> SerdeNames {
    let mut rule = "PascalCase".to_owned();
    let mut names = None;
    for attribute in attributes.iter().filter(|attribute| attribute.path().is_ident("serde")) {
        let parsed = attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename_all") {
                if let Some(value) = serialize_string(&meta)? {
                    rule = value;
                }
            } else if ["tag", "content", "untagged"]
                .iter()
                .any(|name| meta.path.is_ident(name))
            {
                names.get_or_insert(SerdeNames::CaseName);
                skip_value(&meta)?;
            } else if ["into", "remote", "transparent"]
                .iter()
                .any(|name| meta.path.is_ident(name))
            {
                names = Some(SerdeNames::Unknown);
                skip_value(&meta)?;
            } else {
                skip_value(&meta)?;
            }
            Ok(())
        });
        if parsed.is_err() {
            return SerdeNames::Unknown;
        }
    }
    names.unwrap_or(SerdeNames::Plain(rule))
}

/// Whether Serde refuses to serialize the variant (`skip`, `skip_serializing`), so `value()`
/// falls back to the case name.
fn serde_skipped(attributes: &[Attribute]) -> bool {
    let mut skipped = false;
    for attribute in attributes.iter().filter(|attribute| attribute.path().is_ident("serde")) {
        let _ = attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip") || meta.path.is_ident("skip_serializing") {
                skipped = true;
            }
            skip_value(&meta)
        });
    }
    skipped
}

/// The name Serde serializes a unit variant as: its `rename`, or `rule` applied to its name.
fn serde_name(attributes: &[Attribute], variant: &str, rule: &str) -> String {
    let mut renamed = None;
    for attribute in attributes.iter().filter(|attribute| attribute.path().is_ident("serde")) {
        let _ = attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                if let Some(value) = serialize_string(&meta)? {
                    renamed = Some(value);
                }
            } else {
                skip_value(&meta)?;
            }
            Ok(())
        });
    }
    renamed.unwrap_or_else(|| apply_rename_rule(rule, variant))
}

/// Records `variant`'s value in `taken`, failing on a value another case already has. PHP refuses
/// two cases with one value; here one case would be unreachable by value. Values compare by their
/// text, so `5` and `"5"` collide as they do in `to_options()`. A case without an explicit value
/// is known by what `value()` returns for it: its Serde name, or its own name when Serde doesn't
/// serialize it as a plain string.
fn claim_value(
    taken: &mut HashMap<String, String>,
    variant: &syn::Variant,
    explicit: Option<&Value>,
    serde_names: &SerdeNames,
) -> syn::Result<()> {
    let ident = variant.ident.unraw().to_string();
    let value = match (explicit, serde_names) {
        (Some(value), _) => value.to_string(),
        (None, SerdeNames::Unknown) => return Ok(()),
        (None, _) if serde_skipped(&variant.attrs) => ident.clone(),
        (None, SerdeNames::Plain(rule)) => serde_name(&variant.attrs, &ident, rule),
        (None, SerdeNames::CaseName) => ident.clone(),
    };
    if let Some(other) = taken.get(&value) {
        return Err(syn::Error::new_spanned(
            variant,
            format!(
                "duplicate value `{value}`: `{other}` and `{ident}` would both have it; give one of them another \
                 `#[helpers(value = ..)]`"
            ),
        ));
    }
    taken.insert(value, ident);
    Ok(())
}

/// `key = "value"`, or the `serialize` half of `key(serialize = "..", deserialize = "..")`.
fn serialize_string(meta: &syn::meta::ParseNestedMeta) -> syn::Result<Option<String>> {
    if meta.input.peek(syn::Token![=]) {
        let value: LitStr = meta.value()?.parse()?;
        return Ok(Some(value.value()));
    }
    let mut serialize = None;
    meta.parse_nested_meta(|inner| {
        let value: LitStr = inner.value()?.parse()?;
        if inner.path.is_ident("serialize") {
            serialize = Some(value.value());
        }
        Ok(())
    })?;
    Ok(serialize)
}

/// Consumes a Serde option the macro doesn't need: `key`, `key = expr` or `key(...)`.
fn skip_value(meta: &syn::meta::ParseNestedMeta) -> syn::Result<()> {
    if meta.input.peek(syn::Token![=]) {
        let _: Expr = meta.value()?.parse()?;
    } else if meta.input.peek(syn::token::Paren) {
        let content;
        syn::parenthesized!(content in meta.input);
        let _: TokenStream2 = content.parse()?;
    }
    Ok(())
}

/// Serde's `RenameRule::apply_to_variant`.
fn apply_rename_rule(rule: &str, variant: &str) -> String {
    let snake = || {
        let mut snake = String::new();
        for (index, character) in variant.char_indices() {
            if index > 0 && character.is_uppercase() {
                snake.push('_');
            }
            snake.push(character.to_ascii_lowercase());
        }
        snake
    };
    match rule {
        "lowercase" => variant.to_ascii_lowercase(),
        "UPPERCASE" => variant.to_ascii_uppercase(),
        "camelCase" => {
            let mut characters = variant.chars();
            characters.next().map_or_else(String::new, |first| {
                first.to_ascii_lowercase().to_string() + characters.as_str()
            })
        }
        "snake_case" => snake(),
        "SCREAMING_SNAKE_CASE" => snake().to_ascii_uppercase(),
        "kebab-case" => snake().replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => snake().to_ascii_uppercase().replace('_', "-"),
        _ => variant.to_owned(),
    }
}

/// A group that can never match a translation key is a mistake, so it fails to compile.
fn validate_group(group: &str) -> Result<(), String> {
    let edge = |c: char| c.is_whitespace() || c == '.' || c == ':';
    if group.trim().is_empty() || group.starts_with(edge) || group.ends_with(edge) {
        return Err(format!(
            "the label group `{group}` can never match: it's blank, or starts or ends with whitespace, `.` or `:`"
        ));
    }
    Ok(())
}

/// Laravel's `Str::snake` for a type name: an underscore before every ASCII capital but the first
/// (its `(.)(?=[A-Z])`), then lower case (`OrderStatus` is `order_status`, `HTTPMethod` is
/// `h_t_t_p_method`, `StavÚčtu` is `stavúčtu`).
fn snake(name: &str) -> String {
    let mut result = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 {
            result.push('_');
        }
        result.extend(character.to_lowercase());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand_str(source: &str) -> Result<String, String> {
        let input: DeriveInput = syn::parse_str(source).map_err(|error| error.to_string())?;
        expand(&input)
            .map(|tokens| tokens.to_string())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn rejects_what_it_cant_derive() {
        assert!(
            expand_str("struct A;")
                .unwrap_err()
                .contains("only be derived for an enum")
        );
        assert!(expand_str("enum A<T> { B(T) }").unwrap_err().contains("generic enum"));
        assert!(
            expand_str("enum A { B(u8) }")
                .unwrap_err()
                .contains("field-less variants")
        );
        assert!(
            expand_str("enum A { B { x: u8 } }")
                .unwrap_err()
                .contains("field-less variants")
        );
    }

    #[test]
    fn rejects_bad_attributes() {
        assert!(
            expand_str("#[helpers(nope)] enum A { B }")
                .unwrap_err()
                .contains("expected `translated_labels`")
        );
        assert!(
            expand_str("enum A { #[helpers(nope = 1)] B }")
                .unwrap_err()
                .contains("expected `value` or `color`")
        );
        assert!(
            expand_str("enum A { #[helpers(value = 1.5)] B }")
                .unwrap_err()
                .contains("string or an integer")
        );
        assert!(
            expand_str("enum A { #[helpers(value = -x)] B }")
                .unwrap_err()
                .contains("string or an integer")
        );
        assert!(
            expand_str("enum A { #[helpers(value = foo)] B }")
                .unwrap_err()
                .contains("string or an integer")
        );
    }

    #[test]
    fn rejects_groups_that_can_never_match() {
        for group in ["", " ", ".enums", "enums.", "enums:", ":enums", " enums"] {
            let source = format!("#[helpers(translated_labels = {group:?})] enum A {{ B }}");
            assert!(
                expand_str(&source).unwrap_err().contains("can never match"),
                "{group:?}"
            );
        }
        assert!(expand_str("#[helpers(translated_labels = \"billing::enums.status\")] enum A { B }").is_ok());
    }

    #[test]
    fn expands_values_colors_groups_and_labels() {
        let tokens = expand_str(
            "#[helpers(translated_labels, label_with = my::label)] enum OrderStatus { #[helpers(value = -2, color = \"red\")] A, #[helpers(value = \"x\")] B, C }",
        )
        .unwrap();
        assert!(tokens.contains("\"enums.order_status\""));
        assert!(tokens.contains("EnumValue :: Int (- 2i64)") || tokens.contains("EnumValue :: Int (-2i64)"));
        assert!(tokens.contains("\"red\""));
        assert!(tokens.contains("my :: label"));
        assert!(tokens.contains("fn custom_value"));

        let plain = expand_str("enum E {}").unwrap();
        assert!(plain.contains("match * self { }"));
        assert!(!plain.contains("fn custom_value"));
    }

    #[test]
    fn a19_rejects_duplicate_values() {
        // Two explicit values.
        let error = expand_str("enum A { #[helpers(value = 1)] B, #[helpers(value = 1)] C }").unwrap_err();
        assert!(error.contains("duplicate value `1`"), "{error}");
        assert!(expand_str("enum A { #[helpers(value = 0)] B, #[helpers(value = -0)] C }").is_err());

        // An explicit value against another case's Serde name.
        let error =
            expand_str("#[serde(rename_all = \"snake_case\")] enum Plan { Free, #[helpers(value = \"free\")] Legacy }")
                .unwrap_err();
        assert!(error.contains("duplicate value `free`"), "{error}");
        assert!(error.contains("`Free`") && error.contains("`Legacy`"), "{error}");
        assert!(expand_str("enum A { #[serde(rename = \"x\")] B, #[helpers(value = \"x\")] C }").is_err());
        assert!(expand_str("enum A { B, #[helpers(value = \"B\")] C }").is_err());

        // `rename(serialize = ..)`, and Serde options the check doesn't need, are read past.
        assert!(
            expand_str(
                "enum A { #[serde(rename(serialize = \"x\", deserialize = \"y\"))] B, #[helpers(value = \"x\")] C }"
            )
            .is_err()
        );
        assert!(
            expand_str(
                "#[serde(rename_all = \"snake_case\", deny_unknown_fields, bound(serialize = \"\"))] enum A { #[serde(alias = \"q\", skip_deserializing)] B, #[helpers(value = \"b\")] C }"
            )
            .is_err()
        );
        // Strings and integers never collide here, and distinct Serde names pass.
        assert!(
            expand_str(
                "#[serde(rename_all = \"kebab-case\")] enum A { HotNews, #[helpers(value = \"hot_news\")] Old }"
            )
            .is_ok()
        );
    }

    #[test]
    fn a19_serde_names_follow_serde_rename_rules() {
        for (rule, expected) in [
            ("lowercase", "inprogress"),
            ("UPPERCASE", "INPROGRESS"),
            ("PascalCase", "InProgress"),
            ("camelCase", "inProgress"),
            ("snake_case", "in_progress"),
            ("SCREAMING_SNAKE_CASE", "IN_PROGRESS"),
            ("kebab-case", "in-progress"),
            ("SCREAMING-KEBAB-CASE", "IN-PROGRESS"),
        ] {
            let source =
                format!("#[serde(rename_all = {rule:?})] enum A {{ InProgress, #[helpers(value = {expected:?})] B }}");
            assert!(expand_str(&source).is_err(), "{rule}");
        }
    }

    #[test]
    fn a19_accepts_i64_min_and_rejects_out_of_range_values() {
        let tokens = expand_str("enum A { #[helpers(value = -9223372036854775808)] B }").unwrap();
        assert!(tokens.contains("i64 :: MIN"), "{tokens}");
        assert!(
            expand_str("enum A { #[helpers(value = -9223372036854775809)] B }")
                .unwrap_err()
                .contains("out of range")
        );
        assert!(
            expand_str("enum A { #[helpers(value = 9223372036854775808)] B }")
                .unwrap_err()
                .contains("out of range")
        );
    }

    #[test]
    fn cr2_a_case_serde_wont_name_plainly_is_known_by_its_name() {
        // `tag` / `untagged` / a skipped case: the runtime value falls back to the case name.
        assert!(expand_str("#[serde(tag = \"t\")] enum A { B, #[helpers(value = \"B\")] C }").is_err());
        assert!(expand_str("#[serde(untagged)] enum A { B, #[helpers(value = \"B\")] C }").is_err());
        assert!(
            expand_str(
                "#[serde(rename_all = \"snake_case\")] enum S { #[serde(skip)] Foo, #[helpers(value = \"Foo\")] Bar }"
            )
            .is_err()
        );
        assert!(
            expand_str(
                "#[serde(rename_all = \"snake_case\")] enum S { #[serde(skip_serializing)] Foo, #[helpers(value = \"Foo\")] Bar }"
            )
            .is_err()
        );
        // ... and not by the Serde name it never serializes.
        assert!(
            expand_str(
                "#[serde(rename_all = \"snake_case\")] enum S { #[serde(skip)] Foo, #[helpers(value = \"foo\")] Bar }"
            )
            .is_ok()
        );
        // `into` / `remote`: the serialized form is unknown, so only explicit values are compared.
        assert!(expand_str("#[serde(into = \"String\")] enum A { B, #[helpers(value = \"B\")] C }").is_ok());
    }

    #[test]
    fn cr3_raw_identifiers_are_named_without_the_prefix() {
        let tokens = expand_str("enum Kw { r#struct }").unwrap();
        assert!(tokens.contains("\"struct\""), "{tokens}");
        assert!(!tokens.contains("\"r#struct\""), "{tokens}");
        assert!(expand_str("enum Kw { r#struct, #[helpers(value = \"struct\")] B }").is_err());
    }

    #[test]
    fn cr4_an_integer_and_a_string_value_of_one_form_collide() {
        let error = expand_str("enum M { #[helpers(value = 5)] A, #[helpers(value = \"5\")] B }").unwrap_err();
        assert!(error.contains("duplicate value `5`"), "{error}");
    }

    #[test]
    fn cr6_snake_splits_before_ascii_capitals_only() {
        assert_eq!(snake("StavÚčtu"), "stavúčtu");
        assert_eq!(snake("ÚčetStav"), "účet_stav");
    }

    #[test]
    fn snake_cases_like_laravel() {
        assert_eq!(snake("OrderStatus"), "order_status");
        assert_eq!(snake("HTTPMethod"), "h_t_t_p_method");
        assert_eq!(snake("Status"), "status");
    }
}
