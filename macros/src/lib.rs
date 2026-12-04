//! The `#[derive(Helpers)]` macro for [`enums-for-rust-laravel`](https://docs.rs/enums-for-rust-laravel).
//!
//! Use the macro through that crate, which re-exports it next to the `Helpers` trait it
//! implements.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Expr, ExprLit, ExprUnary, Fields, Lit, LitStr, UnOp, parse_macro_input};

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
/// - `value = "in-progress"` or `value = 5`: the case's value, instead of its Serde name.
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
    value: Option<TokenStream2>,
    color: Option<LitStr>,
}

fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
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

    let name = &input.ident;
    let options = enum_options(&input.attrs, &name.to_string())?;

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
        names.push(ident.to_string());

        if let Some(value) = &variant_options.value {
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

fn value_tokens(expression: &Expr) -> syn::Result<TokenStream2> {
    match expression {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text), ..
        }) => Ok(quote!(::enums_for_rust_laravel::EnumValue::String(::std::string::String::from(#text)))),
        Expr::Lit(ExprLit {
            lit: Lit::Int(number), ..
        }) => {
            let number: i64 = number.base10_parse()?;
            Ok(quote!(::enums_for_rust_laravel::EnumValue::Int(#number)))
        }
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_), expr, ..
        }) => match expr.as_ref() {
            Expr::Lit(ExprLit {
                lit: Lit::Int(number), ..
            }) => {
                let number: i64 = number.base10_parse()?;
                let number = -number;
                Ok(quote!(::enums_for_rust_laravel::EnumValue::Int(#number)))
            }
            _ => Err(syn::Error::new_spanned(
                expression,
                "`value` must be a string or an integer literal",
            )),
        },
        _ => Err(syn::Error::new_spanned(
            expression,
            "`value` must be a string or an integer literal",
        )),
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

/// Laravel's `Str::snake` for a type name: an underscore before every capital but the first,
/// then lower case (`OrderStatus` is `order_status`, `HTTPMethod` is `h_t_t_p_method`).
fn snake(name: &str) -> String {
    let mut result = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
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
    fn snake_cases_like_laravel() {
        assert_eq!(snake("OrderStatus"), "order_status");
        assert_eq!(snake("HTTPMethod"), "h_t_t_p_method");
        assert_eq!(snake("Status"), "status");
    }
}
