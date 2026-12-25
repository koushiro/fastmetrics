use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Result, parse_quote};

use crate::{
    label_attributes::{ParsedLabelField, parse_label_fields},
    utils::{cfg_attributes, generic_params, type_uses_params, unraw_ident, wrap_in_const},
};

/// Expands `#[derive(LabelSetSchema)]` for structs with named fields.
pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let parsed_fields = parse_label_fields(input, "LabelSetSchema")?;
    Ok(wrap_in_const(input, expand_impl(input, &parsed_fields)))
}

pub fn expand_impl(input: &DeriveInput, parsed_fields: &[ParsedLabelField<'_>]) -> TokenStream {
    let name = &input.ident;

    let params = generic_params(&input.generics);
    let mut generics = input.generics.clone();
    for ParsedLabelField { field, label } in parsed_fields {
        if label.flatten && type_uses_params(&field.ty, &params) {
            let ty = &field.ty;
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#ty: ::fastmetrics::registry::LabelSetSchema));
        }
    }
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let visit_stmts = parsed_fields.iter().map(|ParsedLabelField { field, label }| {
        let ident = field.ident.as_ref().expect("fields must be named");
        let cfg_attrs = cfg_attributes(&field.attrs);

        if label.skip {
            quote! {}
        } else if label.flatten {
            let ty = &field.ty;
            quote! {
                #(#cfg_attrs)*
                <#ty as ::fastmetrics::registry::LabelSetSchema>::for_each_name(f);
            }
        } else {
            let field_name_tokens = if let Some(rename) = &label.rename {
                rename.to_token_stream()
            } else {
                let ident_str = unraw_ident(ident);
                quote!(#ident_str)
            };

            quote! {
                #(#cfg_attrs)*
                f(#field_name_tokens);
            }
        }
    });

    quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::registry::LabelSetSchema for #name #ty_generics #where_clause {
            fn for_each_name(f: &mut dyn ::core::ops::FnMut(&str)) {
                let _ = &f;
                #(#visit_stmts)*
            }
        }
    }
}
