use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, FieldsNamed, Result};

use crate::{
    label_attributes::LabelAttributes,
    utils::{cfg_attributes, unraw_ident, wrap_in_const},
};

/// Expands `#[derive(LabelSetSchema)]` for structs with named fields.
pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    // Only works for structs with named fields.
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(FieldsNamed { named, .. }) => named,
            _ => {
                let error =
                    "#[derive(LabelSetSchema)] can only be derived for structs with named fields.";
                return Err(Error::new_spanned(name, error));
            },
        },
        _ => {
            let error =
                "#[derive(LabelSetSchema)] can only be derived for structs with named fields.";
            return Err(Error::new_spanned(name, error));
        },
    };

    let parsed_fields = fields
        .iter()
        .map(|field| Ok((field, LabelAttributes::parse(field)?)))
        .collect::<Result<Vec<_>>>()?;

    let visit_stmts = parsed_fields.iter().map(|(field, attrs)| {
        let ident = field.ident.as_ref().expect("fields must be named");
        let cfg_attrs = cfg_attributes(&field.attrs);

        if attrs.label.skip {
            quote! {}
        } else if attrs.label.flatten {
            let ty = &field.ty;
            quote! {
                #(#cfg_attrs)*
                <#ty as ::fastmetrics::raw::LabelSetSchema>::for_each_name(f);
            }
        } else {
            let field_name_tokens = if let Some(rename) = &attrs.label.rename {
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

    let impl_block = quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::raw::LabelSetSchema for #name #ty_generics #where_clause {
            fn for_each_name(f: &mut dyn ::core::ops::FnMut(&str)) {
                let _ = &f;
                #(#visit_stmts)*
            }
        }
    };

    Ok(wrap_in_const(input, impl_block))
}
