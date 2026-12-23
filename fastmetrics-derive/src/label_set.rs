use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Result};

use crate::{
    encode_label_set, label_attributes::parse_label_fields, label_set_schema, utils::wrap_in_const,
};

pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let parsed_fields = parse_label_fields(input, "LabelSet")?;
    let encode_impl = encode_label_set::expand_impl(input, &parsed_fields);
    let schema_impl = label_set_schema::expand_impl(input, &parsed_fields);

    Ok(wrap_in_const(
        input,
        quote! {
            #encode_impl
            #schema_impl
        },
    ))
}
