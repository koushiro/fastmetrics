use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Fields, Index, Member, Result, parse_quote};

use crate::{
    label_attributes::LabelAttribute,
    utils::{cfg_attributes, generic_params, type_uses_params, wrap_in_const},
};

pub fn expand_derive(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;

    let impl_block = match &input.data {
        Data::Enum(data_enum) => expand_enum(input, data_enum)?,
        Data::Struct(data_struct) => expand_struct(input, data_struct)?,
        Data::Union(_) => {
            return Err(Error::new_spanned(
                name,
                "#[derive(FixedCardinality)] cannot be derived for unions",
            ));
        },
    };

    Ok(wrap_in_const(input, impl_block))
}

fn expand_enum(input: &DeriveInput, data_enum: &syn::DataEnum) -> Result<TokenStream> {
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    if data_enum.variants.is_empty() {
        return Err(Error::new_spanned(
            name,
            "#[derive(FixedCardinality)] requires at least one variant in the enum",
        ));
    }

    for variant in &data_enum.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(Error::new_spanned(
                variant,
                "#[derive(FixedCardinality)] can only be used for enums with unit variants",
            ));
        }
        if let Some(attr) = variant.attrs.iter().find(|attr| attr.path().is_ident("label")) {
            return Err(Error::new_spanned(
                attr,
                "`#[label(...)]` is not supported on enum variants",
            ));
        }
    }

    let has_cfg = data_enum.variants.iter().any(|v| !cfg_attributes(&v.attrs).is_empty());

    if !has_cfg {
        let count = data_enum.variants.len();
        let to_index_arms = data_enum.variants.iter().enumerate().map(|(idx, variant)| {
            let ident = &variant.ident;
            quote! { Self::#ident => #idx }
        });
        let from_index_arms = data_enum.variants.iter().enumerate().map(|(idx, variant)| {
            let ident = &variant.ident;
            quote! { #idx => ::core::option::Option::Some(Self::#ident) }
        });

        return Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::fastmetrics::metrics::family::FixedCardinality for #name #ty_generics #where_clause {
                const CARDINALITY: usize = #count;

                #[inline]
                fn to_index(&self) -> usize {
                    match self {
                        #(#to_index_arms,)*
                    }
                }

                #[inline]
                fn from_index(index: usize) -> ::core::option::Option<Self> {
                    match index {
                        #(#from_index_arms,)*
                        _ => ::core::option::Option::None,
                    }
                }
            }
        });
    }

    let count_stmts = data_enum.variants.iter().map(|variant| {
        let cfg_attrs = cfg_attributes(&variant.attrs);
        quote! {
            #(#cfg_attrs)*
            { _count += 1; }
        }
    });

    let to_index_stmts = data_enum.variants.iter().map(|variant| {
        let ident = &variant.ident;
        let cfg_attrs = cfg_attributes(&variant.attrs);
        quote! {
            #(#cfg_attrs)*
            {
                if ::core::matches!(self, Self::#ident) {
                    return _idx;
                }
                _idx += 1;
            }
        }
    });

    let from_index_stmts = data_enum.variants.iter().map(|variant| {
        let ident = &variant.ident;
        let cfg_attrs = cfg_attributes(&variant.attrs);
        quote! {
            #(#cfg_attrs)*
            {
                if index == _idx {
                    return ::core::option::Option::Some(Self::#ident);
                }
                _idx += 1;
            }
        }
    });

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::metrics::family::FixedCardinality for #name #ty_generics #where_clause {
            const CARDINALITY: usize = {
                #[allow(unused_mut)]
                let mut _count = 0usize;
                #(#count_stmts)*
                _count
            };

            #[inline]
            #[allow(unused_mut, unused_assignments)]
            fn to_index(&self) -> usize {
                let mut _idx = 0usize;
                #(#to_index_stmts)*
                ::core::unreachable!()
            }

            #[inline]
            #[allow(unused_mut, unused_assignments)]
            fn from_index(index: usize) -> ::core::option::Option<Self> {
                let mut _idx = 0usize;
                #(#from_index_stmts)*
                ::core::option::Option::None
            }
        }
    })
}

fn expand_struct(input: &DeriveInput, data_struct: &syn::DataStruct) -> Result<TokenStream> {
    let name = &input.ident;

    let (fields, is_named) = match &data_struct.fields {
        Fields::Unit => {
            let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
            return Ok(quote! {
                #[automatically_derived]
                impl #impl_generics ::fastmetrics::metrics::family::FixedCardinality for #name #ty_generics #where_clause {
                    const CARDINALITY: usize = 1;

                    #[inline]
                    fn to_index(&self) -> usize {
                        0
                    }

                    #[inline]
                    fn from_index(index: usize) -> ::core::option::Option<Self> {
                        if index == 0 {
                            ::core::option::Option::Some(Self)
                        } else {
                            ::core::option::Option::None
                        }
                    }
                }
            });
        },
        Fields::Named(named) => (&named.named, true),
        Fields::Unnamed(unnamed) => (&unnamed.unnamed, false),
    };

    if fields.is_empty() {
        let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
        let construct = if is_named {
            quote! { Self {} }
        } else {
            quote! { Self() }
        };
        return Ok(quote! {
            #[automatically_derived]
            impl #impl_generics ::fastmetrics::metrics::family::FixedCardinality for #name #ty_generics #where_clause {
                const CARDINALITY: usize = 1;

                #[inline]
                fn to_index(&self) -> usize {
                    0
                }

                #[inline]
                fn from_index(index: usize) -> ::core::option::Option<Self> {
                    if index == 0 {
                        ::core::option::Option::Some(#construct)
                    } else {
                        ::core::option::Option::None
                    }
                }
            }
        });
    }

    let field_entries: Vec<_> = fields
        .iter()
        .enumerate()
        .map(|(idx, field)| {
            let label = LabelAttribute::parse(field)?;
            let member = match &field.ident {
                Some(ident) => Member::Named(ident.clone()),
                None => Member::Unnamed(Index::from(idx)),
            };
            let var = format_ident!("__fm_field_{idx}");
            let cfg_attrs = cfg_attributes(&field.attrs);
            Ok((field, label, member, var, cfg_attrs))
        })
        .collect::<Result<Vec<_>>>()?;

    let params = generic_params(&input.generics);
    let mut generics = input.generics.clone();
    for (field, label, _, _, _) in &field_entries {
        if type_uses_params(&field.ty, &params) {
            let ty = &field.ty;
            if label.skip {
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote!(#ty: ::core::default::Default));
            } else {
                generics
                    .make_where_clause()
                    .predicates
                    .push(parse_quote!(#ty: ::fastmetrics::metrics::family::FixedCardinality));
            }
        }
    }
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let card_stmts = field_entries.iter().filter(|(_, label, _, _, _)| !label.skip).map(
        |(field, _, _, _, cfg_attrs)| {
            let ty = &field.ty;
            quote! {
                #(#cfg_attrs)*
                {
                    _total = match _total.checked_mul(<#ty as ::fastmetrics::metrics::family::FixedCardinality>::CARDINALITY) {
                        ::core::option::Option::Some(v) => v,
                        ::core::option::Option::None => ::core::panic!("FixedCardinality overflow"),
                    };
                }
            }
        },
    );

    let to_index_stmts = field_entries.iter().filter(|(_, label, _, _, _)| !label.skip).map(
        |(field, _, member, _, cfg_attrs)| {
            let ty = &field.ty;
            quote! {
                #(#cfg_attrs)*
                {
                    let _card = <#ty as ::fastmetrics::metrics::family::FixedCardinality>::CARDINALITY;
                    let _field_idx = <#ty as ::fastmetrics::metrics::family::FixedCardinality>::to_index(&self.#member);
                    ::core::debug_assert!(
                        _field_idx < _card,
                        "FixedCardinality::to_index returned out-of-bounds index",
                    );
                    _index = _index * _card + _field_idx;
                }
            }
        },
    );

    let from_index_stmts = field_entries.iter().rev().map(|(field, label, _, var, cfg_attrs)| {
        let ty = &field.ty;
        if label.skip {
            quote! {
                #(#cfg_attrs)*
                let #var = <#ty as ::core::default::Default>::default();
            }
        } else {
            quote! {
                #(#cfg_attrs)*
                let #var = {
                    let _card = <#ty as ::fastmetrics::metrics::family::FixedCardinality>::CARDINALITY;
                    let _field_idx = _rem % _card;
                    _rem /= _card;
                    <#ty as ::fastmetrics::metrics::family::FixedCardinality>::from_index(_field_idx)?
                };
            }
        }
    });

    let construct = if is_named {
        let inits = field_entries.iter().map(|(field, _, _, var, cfg_attrs)| {
            let ident = field.ident.as_ref().expect("named field must have ident");
            quote! {
                #(#cfg_attrs)*
                #ident: #var,
            }
        });
        quote! { Self { #(#inits)* } }
    } else {
        let inits = field_entries.iter().map(|(_, _, _, var, cfg_attrs)| {
            quote! {
                #(#cfg_attrs)*
                #var,
            }
        });
        quote! { Self( #(#inits)* ) }
    };

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::fastmetrics::metrics::family::FixedCardinality for #name #ty_generics #where_clause {
            const CARDINALITY: usize = {
                #[allow(unused_mut)]
                let mut _total = 1usize;
                #(#card_stmts)*
                _total
            };

            #[inline]
            #[allow(unused_mut)]
            fn to_index(&self) -> usize {
                let mut _index = 0usize;
                #(#to_index_stmts)*
                _index
            }

            #[inline]
            #[allow(unused_mut, unused_assignments)]
            fn from_index(index: usize) -> ::core::option::Option<Self> {
                if index >= Self::CARDINALITY {
                    return ::core::option::Option::None;
                }
                let mut _rem = index;
                #(#from_index_stmts)*
                let _ = _rem;
                ::core::option::Option::Some(#construct)
            }
        }
    })
}
