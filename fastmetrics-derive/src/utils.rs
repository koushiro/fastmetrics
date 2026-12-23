use std::collections::HashSet;

use proc_macro2::{TokenStream, TokenTree};
use quote::{ToTokens as _, quote};
use syn::{
    Attribute, Data, DeriveInput, Error, Expr, ExprLit, Field, Fields, FieldsNamed,
    GenericArgument, GenericParam, Generics, Ident, Lit, LitStr, Path, PathArguments, Result,
    ReturnType, Token, Type, TypeParamBound, ext::IdentExt as _, punctuated::Punctuated,
};

/// Returns the identifier name with any raw-identifier prefix (`r#`) removed.
pub fn unraw_ident(ident: &Ident) -> String {
    ident.unraw().to_string()
}

/// Collects `#[cfg(...)]` attributes so generated code mirrors conditional compilation on fields
/// and enum variants.
pub fn cfg_attributes(attrs: &[Attribute]) -> Vec<&Attribute> {
    attrs.iter().filter(|attr| attr.path().is_ident("cfg")).collect()
}

/// Generic parameter identifiers declared on an item (types, consts, and lifetimes).
pub struct GenericParams<'a> {
    types_and_consts: HashSet<&'a Ident>,
    lifetimes: HashSet<&'a Ident>,
}

impl GenericParams<'_> {
    fn is_empty(&self) -> bool {
        self.types_and_consts.is_empty() && self.lifetimes.is_empty()
    }
}

/// Collects all generic parameter identifiers (type, const, and lifetime) declared on an item.
pub fn generic_params(generics: &Generics) -> GenericParams<'_> {
    let mut types_and_consts = HashSet::new();
    let mut lifetimes = HashSet::new();
    for param in &generics.params {
        match param {
            GenericParam::Type(ty) => {
                types_and_consts.insert(&ty.ident);
            },
            GenericParam::Const(c) => {
                types_and_consts.insert(&c.ident);
            },
            GenericParam::Lifetime(lt) => {
                lifetimes.insert(&lt.lifetime.ident);
            },
        }
    }
    GenericParams { types_and_consts, lifetimes }
}

/// Returns `true` if `ty` references any generic parameter (type, const, or lifetime) in `params`.
pub fn type_uses_params(ty: &Type, params: &GenericParams<'_>) -> bool {
    if params.is_empty() {
        return false;
    }

    match ty {
        Type::Path(type_path) => {
            if let Some(qself) = &type_path.qself
                && type_uses_params(&qself.ty, params)
            {
                return true;
            }
            if type_path.qself.is_none()
                && type_path.path.leading_colon.is_none()
                && let Some(first) = type_path.path.segments.first()
                && params.types_and_consts.contains(&first.ident)
            {
                return true;
            }
            path_uses_params(&type_path.path, params)
        },
        Type::Reference(ty_ref) => {
            ty_ref.lifetime.as_ref().is_some_and(|lt| params.lifetimes.contains(&lt.ident))
                || type_uses_params(&ty_ref.elem, params)
        },
        Type::Array(ty_arr) => {
            type_uses_params(&ty_arr.elem, params)
                || tokens_use_params(ty_arr.len.to_token_stream(), params)
        },
        Type::Slice(ty_slice) => type_uses_params(&ty_slice.elem, params),
        Type::Tuple(ty_tuple) => ty_tuple.elems.iter().any(|elem| type_uses_params(elem, params)),
        Type::Paren(ty_paren) => type_uses_params(&ty_paren.elem, params),
        Type::Group(ty_group) => type_uses_params(&ty_group.elem, params),
        Type::Ptr(ty_ptr) => type_uses_params(&ty_ptr.elem, params),
        Type::ImplTrait(impl_trait) => {
            impl_trait.bounds.iter().any(|bound| bound_uses_params(bound, params))
        },
        Type::TraitObject(trait_obj) => {
            trait_obj.bounds.iter().any(|bound| bound_uses_params(bound, params))
        },
        _ => false,
    }
}

fn path_uses_params(path: &Path, params: &GenericParams<'_>) -> bool {
    path.segments.iter().any(|seg| match &seg.arguments {
        PathArguments::None => false,
        PathArguments::AngleBracketed(args) => args.args.iter().any(|arg| match arg {
            GenericArgument::Type(ty) => type_uses_params(ty, params),
            GenericArgument::Lifetime(lt) => params.lifetimes.contains(&lt.ident),
            GenericArgument::Const(expr) => tokens_use_params(expr.to_token_stream(), params),
            GenericArgument::AssocType(assoc) => type_uses_params(&assoc.ty, params),
            GenericArgument::AssocConst(assoc) => {
                tokens_use_params(assoc.value.to_token_stream(), params)
            },
            GenericArgument::Constraint(constraint) => {
                constraint.bounds.iter().any(|bound| bound_uses_params(bound, params))
            },
            _ => false,
        }),
        PathArguments::Parenthesized(args) => {
            args.inputs.iter().any(|arg| type_uses_params(&arg.ty, params))
                || matches!(&args.output, ReturnType::Type(_, ty) if type_uses_params(ty, params))
        },
    })
}

fn bound_uses_params(bound: &TypeParamBound, params: &GenericParams<'_>) -> bool {
    match bound {
        TypeParamBound::Trait(trait_bound) => path_uses_params(&trait_bound.path, params),
        TypeParamBound::Lifetime(lt) => params.lifetimes.contains(&lt.ident),
        _ => false,
    }
}

fn tokens_use_params(tokens: TokenStream, params: &GenericParams<'_>) -> bool {
    tokens.into_iter().any(|tt| match tt {
        TokenTree::Ident(ident) => params.types_and_consts.contains(&ident),
        TokenTree::Group(group) => tokens_use_params(group.stream(), params),
        _ => false,
    })
}

/// Extracts the named fields of a struct or returns a uniform derive error.
pub fn named_struct_fields<'a>(
    input: &'a DeriveInput,
    macro_name: &str,
) -> Result<&'a Punctuated<Field, Token![,]>> {
    match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(FieldsNamed { named, .. }) => Ok(named),
            _ => Err(Error::new_spanned(
                &input.ident,
                format!(
                    "#[derive({macro_name})] can only be derived for structs with named fields."
                ),
            )),
        },
        _ => Err(Error::new_spanned(
            &input.ident,
            format!("#[derive({macro_name})] can only be derived for structs with named fields."),
        )),
    }
}

/// Wraps the impl block in a "dummy const"
pub fn wrap_in_const(input: &DeriveInput, impl_block: TokenStream) -> TokenStream {
    let attrs = input.attrs.iter().filter(|attr| is_lint_attribute(attr));

    quote! {
        #[doc(hidden)]
        #[allow(deprecated)]
        #(#attrs)*
        const _: () = {
            #impl_block
        };
    }
}

// Check if the attribute is `#[allow(..)]`, `#[deny(..)]`, `#[forbid(..)]` or `#[warn(..)]`.
pub fn is_lint_attribute(attr: &Attribute) -> bool {
    attr.path().is_ident("allow")
        || attr.path().is_ident("deny")
        || attr.path().is_ident("forbid")
        || attr.path().is_ident("warn")
}

/// Represents either a string literal or an arbitrary expression that evaluates to a string.
pub enum StringValue {
    /// String literal: "name"
    Literal(LitStr),
    /// Any expression expected to evaluate to a string: CONST, function_call(), concat!(...), etc.
    Expression(TokenStream),
}

impl StringValue {
    /// Build a `StringValue` from a parsed expression.
    ///
    /// Accepts:
    /// - string literals: "abc"
    /// - path expressions: CONST_STR, module::CONST
    /// - function calls: some_fn(), module::some_fn()
    /// - method calls: obj.method()
    /// - field access: obj.field
    /// - index access: arr[0]
    /// - macro invocations: concat!("a", "b"), format!("x")
    /// - conditional expressions: if .. { .. } else { .. }
    /// - match expressions: match x { ... }
    /// - reference / try / paren / group wrappers
    pub fn from_expr(expr: &Expr) -> Result<Self> {
        match expr {
            Expr::Lit(ExprLit { lit: Lit::Str(s), .. }) => Ok(Self::Literal(s.clone())),
            Expr::Path(_)
            | Expr::Call(_)
            | Expr::MethodCall(_)
            | Expr::Field(_)
            | Expr::Index(_)
            | Expr::Macro(_)
            | Expr::If(_)
            | Expr::Match(_)
            | Expr::Reference(_)
            | Expr::Try(_) => Ok(Self::Expression(quote!(#expr))),
            Expr::Paren(paren) => Self::from_expr(&paren.expr),
            Expr::Group(group) => Self::from_expr(&group.expr),
            _ => Err(syn::Error::new_spanned(
                expr,
                "expect a string literal or any expression that evaluates to a string",
            )),
        }
    }

    /// Convert into tokens ready for insertion in generated code.
    pub fn to_token_stream(&self) -> TokenStream {
        match self {
            Self::Literal(lit) => quote!(#lit),
            Self::Expression(ts) => ts.clone(),
        }
    }
}
