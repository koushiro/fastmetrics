use proc_macro2::Span;
use syn::{
    DeriveInput, Error, Field, Meta, Result, Token, punctuated::Punctuated, spanned::Spanned,
};

use crate::utils::{StringValue, named_struct_fields};

/// A struct field paired with its parsed `#[label(...)]` attributes.
pub struct ParsedLabelField<'a> {
    pub field: &'a Field,
    pub label: LabelAttribute,
}

/// Validates that `input` is a struct with named fields and parses `#[label(...)]` on every field.
pub fn parse_label_fields<'a>(
    input: &'a DeriveInput,
    macro_name: &str,
) -> Result<Vec<ParsedLabelField<'a>>> {
    let fields = named_struct_fields(input, macro_name)?;
    fields
        .iter()
        .map(|field| Ok(ParsedLabelField { field, label: LabelAttribute::parse(field)? }))
        .collect()
}

/// Individual settings supported within `#[label(...)]` attributes on a field.
#[derive(Default)]
pub struct LabelAttribute {
    /// Skips the field entirely when encoding labels or visiting schema names.
    pub skip: bool,
    /// Flattens the field, delegating to the nested label set implementation.
    pub flatten: bool,
    /// Overrides the generated label name.
    pub rename: Option<StringValue>,
}

impl LabelAttribute {
    /// Parses and validates all `#[label(...)]` attributes on `field` in a single pass.
    pub(crate) fn parse(field: &Field) -> Result<Self> {
        let mut skip_span: Option<Span> = None;
        let mut flatten_span: Option<Span> = None;
        let mut rename: Option<StringValue> = None;
        let mut second_exclusive_span: Option<Span> = None;

        for attr in field.attrs.iter().filter(|attr| attr.path().is_ident("label")) {
            let nested = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
            for meta in nested {
                match meta {
                    // #[label(skip)]
                    Meta::Path(path) if path.is_ident("skip") => {
                        if skip_span.is_some() {
                            return Err(Error::new_spanned(path, "duplicated `skip` attribute"));
                        }
                        if flatten_span.is_some() && second_exclusive_span.is_none() {
                            second_exclusive_span = Some(path.span());
                        }
                        skip_span = Some(path.span());
                    },

                    // #[label(flatten)]
                    Meta::Path(path) if path.is_ident("flatten") => {
                        if flatten_span.is_some() {
                            return Err(Error::new_spanned(path, "duplicated `flatten` attribute"));
                        }
                        if skip_span.is_some() && second_exclusive_span.is_none() {
                            second_exclusive_span = Some(path.span());
                        }
                        flatten_span = Some(path.span());
                    },

                    // #[label(rename = "...")]
                    Meta::NameValue(nv) if nv.path.is_ident("rename") => {
                        if rename.is_some() {
                            return Err(Error::new_spanned(nv, "duplicated `rename` attribute"));
                        }
                        rename = Some(StringValue::from_expr(&nv.value)?);
                    },

                    // unrecognized label attribute
                    _ => {
                        return Err(Error::new_spanned(meta, "unrecognized label attribute"));
                    },
                }
            }
        }

        if let Some(span) = second_exclusive_span {
            return Err(Error::new(span, "`skip`, `flatten` attributes are mutually exclusive"));
        }

        if rename.is_some() {
            if let Some(span) = skip_span {
                return Err(Error::new(
                    span,
                    "`skip` attribute cannot coexist with other label attributes",
                ));
            }
            if let Some(span) = flatten_span {
                return Err(Error::new(
                    span,
                    "`flatten` attribute cannot coexist with other label attributes",
                ));
            }
        }

        Ok(Self { skip: skip_span.is_some(), flatten: flatten_span.is_some(), rename })
    }
}
