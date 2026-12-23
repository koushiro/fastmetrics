use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Result, parse_quote};

use crate::{
    label_attributes::{ParsedLabelField, parse_label_fields},
    utils::{cfg_attributes, generic_params, type_uses_params, unraw_ident, wrap_in_const},
};

pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let parsed_fields = parse_label_fields(input, "EncodeLabelSet")?;
    Ok(wrap_in_const(input, expand_impl(input, &parsed_fields)))
}

pub fn expand_impl(input: &DeriveInput, parsed_fields: &[ParsedLabelField<'_>]) -> TokenStream {
    let name = &input.ident;

    let params = generic_params(&input.generics);
    let mut generics = input.generics.clone();
    for ParsedLabelField { field, label } in parsed_fields {
        if label.skip || !type_uses_params(&field.ty, &params) {
            continue;
        }
        let ty = &field.ty;
        if label.flatten {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#ty: ::fastmetrics::encoder::EncodeLabelSet));
        } else {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#ty: ::fastmetrics::encoder::EncodeLabelValue));
        }
    }
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let encode_stmts = parsed_fields.iter().map(|ParsedLabelField { field, label }| {
        let ident = field.ident.as_ref().expect("fields must be named");
        let cfg_attrs = cfg_attributes(&field.attrs);

        // #[label(skip)] -> no encoding for this field
        if label.skip {
            return quote! {};
        }

        // #[label(flatten)] -> encode nested label set
        if label.flatten {
            return quote! {
                #(#cfg_attrs)*
                ::fastmetrics::encoder::EncodeLabelSet::encode(&self.#ident, encoder)?;
            };
        }

        // Determine the label name: rename override or field ident
        let field_name_tokens = if let Some(rename) = &label.rename {
            rename.to_token_stream()
        } else {
            let ident_str = unraw_ident(ident);
            quote!(#ident_str)
        };

        quote! {
            #(#cfg_attrs)*
            encoder.encode(#field_name_tokens, &self.#ident)?;
        }
    });

    quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::encoder::EncodeLabelSet for #name #ty_generics #where_clause {
            fn encode(&self, encoder: &mut dyn ::fastmetrics::encoder::LabelSetEncoder) -> ::fastmetrics::error::Result<()> {
                let _ = &encoder;
                #(#encode_stmts)*

                ::core::result::Result::Ok(())
            }
        }
    }
}
