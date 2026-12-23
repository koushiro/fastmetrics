use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{
    DeriveInput, Error, Expr, ExprLit, Field, Ident, Lit, LitStr, Meta, MetaNameValue, Result,
    Token, parse_quote, punctuated::Punctuated, spanned::Spanned,
};

use crate::utils::{
    StringValue, cfg_attributes, generic_params, named_struct_fields, type_uses_params,
    unraw_ident, wrap_in_const,
};

pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let fields = named_struct_fields(input, "Register")?;

    let parsed_fields = fields
        .iter()
        .map(|field| Ok((field, FieldAttributes::parse(field)?)))
        .collect::<Result<Vec<_>>>()?;

    let params = generic_params(&input.generics);
    let mut generics = input.generics.clone();
    for (field, field_attrs) in &parsed_fields {
        if field_attrs.register.skip || !type_uses_params(&field.ty, &params) {
            continue;
        }
        let ty = &field.ty;
        if field_attrs.register.flatten || field_attrs.register.subsystem.is_some() {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#ty: ::fastmetrics::registry::Register));
        } else {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#ty: ::fastmetrics::registry::Metric + ::core::clone::Clone));
        }
    }
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    // Generate register code for each field
    let register_stmts = parsed_fields.iter().map(|(field, field_attrs)| {
        let field_ident = field.ident.as_ref().expect("fields must be named");
        let cfg_attrs = cfg_attributes(&field.attrs);

        // #[register(skip)] -> no registration for this field
        if field_attrs.register.skip {
            return quote! {};
        }

        // #[register(flatten)] or #[register(subsystem = "...")] -> delegate to nested Register
        if field_attrs.register.flatten || field_attrs.register.subsystem.is_some() {
            return match &field_attrs.register.subsystem {
                Some(subsystem_name) => {
                    let subsystem_expr = subsystem_name.to_token_stream();
                    quote! {
                        #(#cfg_attrs)*
                        registry.with_subsystem(#subsystem_expr, |subsystem| {
                            ::fastmetrics::registry::Register::register(&self.#field_ident, subsystem)
                        })?;
                    }
                },
                None => {
                    quote! {
                        #(#cfg_attrs)*
                        ::fastmetrics::registry::Register::register(&self.#field_ident, registry)?;
                    }
                },
            };
        }

        // Metric name: rename override or field ident
        let metric_name = match &field_attrs.register.rename {
            Some(rename) => rename.to_token_stream(),
            None => {
                let field_name = unraw_ident(field_ident);
                let name_lit_str = LitStr::new(&field_name, field_ident.span());
                quote!(#name_lit_str)
            },
        };

        // Help text: explicit help attribute or extracted doc comments
        let help = match &field_attrs.register.help {
            Some(help) => help.to_token_stream(),
            None => {
                let help_text = field_attrs.docs.join(" ");
                let help_lit_str = LitStr::new(&help_text, proc_macro2::Span::call_site());
                quote!(#help_lit_str)
            },
        };

        // Generate `register` code based on unit attribute
        match &field_attrs.register.unit {
            Some(UnitValue::Variant(unit_variant)) => {
                quote! {
                    #(#cfg_attrs)*
                    registry.register_with_unit(
                        #metric_name,
                        #help,
                        ::fastmetrics::registry::Unit::#unit_variant,
                        ::core::clone::Clone::clone(&self.#field_ident),
                    )?;
                }
            },
            Some(UnitValue::StringValue(unit_str)) => {
                let unit_expr = unit_str.to_token_stream();
                quote! {
                    #(#cfg_attrs)*
                    registry.register_with_unit(
                        #metric_name,
                        #help,
                        ::fastmetrics::registry::Unit::Other(
                            ::core::convert::Into::into(#unit_expr),
                        ),
                        ::core::clone::Clone::clone(&self.#field_ident),
                    )?;
                }
            },
            None => {
                quote! {
                    #(#cfg_attrs)*
                    registry.register(
                        #metric_name,
                        #help,
                        ::core::clone::Clone::clone(&self.#field_ident),
                    )?;
                }
            },
        }
    });

    // Generate the `Register` trait implementation
    let impl_block = quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::registry::Register for #name #ty_generics #where_clause {
            fn register(&self, registry: &mut ::fastmetrics::registry::Registry) -> ::core::result::Result<(), ::fastmetrics::error::Error> {
                let _ = &registry;
                #(#register_stmts)*

                ::core::result::Result::Ok(())
            }
        }
    };

    Ok(wrap_in_const(input, impl_block))
}

struct FieldAttributes {
    // #[register(...)]
    register: FieldRegisterAttribute,
    // multiple #[doc = "..."]
    docs: Vec<String>,
}

impl FieldAttributes {
    fn parse(field: &Field) -> Result<Self> {
        Ok(Self {
            register: FieldRegisterAttribute::parse(field)?,
            docs: extract_doc_comments(field),
        })
    }
}

/// Parsed `#[register(...)]` configuration for a single struct field.
struct FieldRegisterAttribute {
    /// Skips registering this field.
    skip: bool,
    /// Delegates registration directly to the nested `Register` field.
    flatten: bool,
    /// Registers the nested `Register` field inside a scoped subsystem.
    subsystem: Option<StringValue>,
    /// Custom metric name overriding the field identifier.
    rename: Option<StringValue>,
    /// Custom help text overriding doc comments.
    help: Option<StringValue>,
    /// Metric unit (`unit(Bytes)` or `unit = "bytes"`).
    unit: Option<UnitValue>,
}

/// Unit specification parsed from `unit(Variant)` or `unit = "..."`.
enum UnitValue {
    /// Predefined `Unit` enum variant identifier (e.g. `Bytes`).
    Variant(Ident),
    /// Custom unit string literal or expression (e.g. `"bytes"` or `UNIT_CONST`).
    StringValue(StringValue),
}

impl FieldRegisterAttribute {
    /// Parses and validates all `#[register(...)]` attributes on `field` in a single pass.
    fn parse(field: &Field) -> Result<Self> {
        let mut skip_span: Option<Span> = None;
        let mut flatten_span: Option<Span> = None;
        let mut subsystem: Option<(StringValue, Span)> = None;
        let mut second_exclusive_span: Option<Span> = None;

        let mut rename: Option<StringValue> = None;
        let mut help: Option<StringValue> = None;
        let mut unit: Option<UnitValue> = None;

        for attr in field.attrs.iter().filter(|attr| attr.path().is_ident("register")) {
            let nested = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
            for meta in nested {
                match meta {
                    // #[register(skip)]
                    Meta::Path(path) if path.is_ident("skip") => {
                        if skip_span.is_some() {
                            return Err(Error::new_spanned(path, "duplicated `skip` attribute"));
                        }
                        if (flatten_span.is_some() || subsystem.is_some())
                            && second_exclusive_span.is_none()
                        {
                            second_exclusive_span = Some(path.span());
                        }
                        skip_span = Some(path.span());
                    },

                    // #[register(flatten)]
                    Meta::Path(path) if path.is_ident("flatten") => {
                        if flatten_span.is_some() {
                            return Err(Error::new_spanned(path, "duplicated `flatten` attribute"));
                        }
                        if (skip_span.is_some() || subsystem.is_some())
                            && second_exclusive_span.is_none()
                        {
                            second_exclusive_span = Some(path.span());
                        }
                        flatten_span = Some(path.span());
                    },

                    // #[register(subsystem = "...")]
                    Meta::NameValue(nv) if nv.path.is_ident("subsystem") => {
                        if subsystem.is_some() {
                            return Err(Error::new_spanned(nv, "duplicated `subsystem` attribute"));
                        }
                        if (skip_span.is_some() || flatten_span.is_some())
                            && second_exclusive_span.is_none()
                        {
                            second_exclusive_span = Some(nv.span());
                        }
                        let span = nv.span();
                        subsystem = Some((StringValue::from_expr(&nv.value)?, span));
                    },

                    // #[register(rename = "...")]
                    Meta::NameValue(nv) if nv.path.is_ident("rename") => {
                        if rename.is_some() {
                            return Err(Error::new_spanned(nv, "duplicated `rename` attribute"));
                        }
                        rename = Some(StringValue::from_expr(&nv.value)?);
                    },

                    // #[register(help = "...")]
                    Meta::NameValue(nv) if nv.path.is_ident("help") => {
                        if help.is_some() {
                            return Err(Error::new_spanned(nv, "duplicated `help` attribute"));
                        }
                        help = Some(StringValue::from_expr(&nv.value)?);
                    },

                    // #[register(unit = "...")]
                    Meta::NameValue(nv) if nv.path.is_ident("unit") => {
                        if unit.is_some() {
                            return Err(Error::new_spanned(nv, "duplicated `unit` attribute"));
                        }
                        unit = Some(UnitValue::StringValue(StringValue::from_expr(&nv.value)?));
                    },

                    // #[register(unit(Variant))]
                    Meta::List(list) if list.path.is_ident("unit") => {
                        if unit.is_some() {
                            return Err(Error::new_spanned(list, "duplicated `unit` attribute"));
                        }
                        let variant = list.parse_args::<Ident>()?;
                        unit = Some(UnitValue::Variant(variant));
                    },

                    // unrecognized
                    _ => {
                        return Err(Error::new_spanned(meta, "unrecognized register attribute"));
                    },
                }
            }
        }

        if let Some(span) = second_exclusive_span {
            return Err(Error::new(
                span,
                "`skip`, `flatten`, `subsystem` attributes are mutually exclusive",
            ));
        }

        let has_non_exclusive = rename.is_some() || help.is_some() || unit.is_some();
        if has_non_exclusive {
            if let Some(span) = skip_span {
                return Err(Error::new(
                    span,
                    "`skip` attribute cannot coexist with other register attributes",
                ));
            }
            if let Some(span) = flatten_span {
                return Err(Error::new(
                    span,
                    "`flatten` attribute cannot coexist with other register attributes",
                ));
            }
            if let Some((_, span)) = &subsystem {
                return Err(Error::new(
                    *span,
                    "`subsystem` attribute cannot coexist with other register attributes",
                ));
            }
        }

        Ok(Self {
            skip: skip_span.is_some(),
            flatten: flatten_span.is_some(),
            subsystem: subsystem.map(|(value, _)| value),
            rename,
            help,
            unit,
        })
    }
}

/// Extracts non-empty trimmed doc comment lines from a struct field.
fn extract_doc_comments(field: &Field) -> Vec<String> {
    // multiline comments (`/** ... */`) may have LFs (`\n`) in them,
    // we need to split, so we could handle the lines correctly
    //
    // we also need to remove leading and trailing blank lines
    field
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("doc"))
        .filter_map(|attr| match &attr.meta {
            // non #[doc = "..."] attributes are not our concern
            // we leave them for rustc to handle
            Meta::NameValue(MetaNameValue {
                value: Expr::Lit(ExprLit { lit: Lit::Str(s), .. }),
                ..
            }) => Some(s.value()),
            _ => None,
        })
        .flat_map(|doc| {
            doc.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}
