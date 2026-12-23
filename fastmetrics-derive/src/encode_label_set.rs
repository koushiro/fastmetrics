use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, FieldsNamed, Result, parse_quote};

use crate::{
    label_attributes::LabelAttributes,
    utils::{cfg_attributes, generic_type_params, type_uses_params, unraw_ident, wrap_in_const},
};

pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;

    // Only works for structs with named fields
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(FieldsNamed { named, .. }) => named,
            _ => {
                let error =
                    "#[derive(EncodeLabelSet)] can only be used for structs with named fields.";
                return Err(Error::new_spanned(name, error));
            },
        },
        _ => {
            let error = "#[derive(EncodeLabelSet)] can only be used for structs.";
            return Err(Error::new_spanned(name, error));
        },
    };

    // Process all fields with #[label(...)] attributes
    let parsed_fields = fields
        .iter()
        .map(|field| Ok((field, LabelAttributes::parse(field)?)))
        .collect::<Result<Vec<_>>>()?;

    let type_params = generic_type_params(&input.generics);
    let mut generics = input.generics.clone();
    for (field, attrs) in &parsed_fields {
        if attrs.label.skip || !type_uses_params(&field.ty, &type_params) {
            continue;
        }
        let ty = &field.ty;
        if attrs.label.flatten {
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

    let encode_stmts = parsed_fields
        .iter()
        .map(|(field, attrs)| {
            let ident = field.ident.as_ref().expect("fields must be named");
            let cfg_attrs = cfg_attributes(&field.attrs);

            // #[label(skip)] -> no encoding for this field
            if attrs.label.skip {
                return Ok(quote! { /* skip */ });
            }

            // #[label(flatten)] -> encode nested label set
            if attrs.label.flatten {
                return Ok(quote! {
                    #(#cfg_attrs)*
                    ::fastmetrics::encoder::EncodeLabelSet::encode(&self.#ident, encoder)?;
                });
            }

            // Determine the label name: rename override or field ident
            let field_name_tokens = if let Some(rename) = &attrs.label.rename {
                rename.to_token_stream()
            } else {
                let ident_str = unraw_ident(ident);
                quote!(#ident_str)
            };

            Ok(quote! {
                #(#cfg_attrs)*
                encoder.encode(#field_name_tokens, &self.#ident)?;
            })
        })
        .collect::<Result<Vec<_>>>()?;

    // Generate the `EncodeLabelSet` implementation
    let impl_block = quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::encoder::EncodeLabelSet for #name #ty_generics #where_clause {
            fn encode(&self, encoder: &mut dyn ::fastmetrics::encoder::LabelSetEncoder) -> ::fastmetrics::error::Result<()> {
                let _ = &encoder;
                #(#encode_stmts)*

                ::core::result::Result::Ok(())
            }
        }
    };

    Ok(wrap_in_const(input, impl_block))
}
