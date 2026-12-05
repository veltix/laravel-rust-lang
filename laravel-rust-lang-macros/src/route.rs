use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{Expr, Token};

/// Expands `route!` or `redirect!` into a call of `laravel_rust_lang::url::{function}`.
pub fn expand(input: TokenStream, function: &str) -> TokenStream {
    match parse(input) {
        Ok((handler, locale, params)) => {
            let function = syn::Ident::new(function, proc_macro2::Span::call_site());
            let locale = match locale {
                Some(locale) => quote!(::core::option::Option::Some(::core::convert::AsRef::<str>::as_ref(&(#locale)))),
                None => quote!(::core::option::Option::None),
            };
            quote! {
                ::laravel_rust_lang::url::#function(
                    #handler,
                    #locale,
                    ::laravel_rust_lang::__laravel::url::route!(@params #(#params),*),
                )
            }
        }
        Err(error) => error.to_compile_error(),
    }
}

/// The handler, the `locale = expr` argument, and the remaining arguments, which keep the
/// framework's syntax: `key = value` parses as an assignment expression and prints back as written.
fn parse(input: TokenStream) -> syn::Result<(Expr, Option<Expr>, Vec<Expr>)> {
    let arguments = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    let mut locale = None;
    let mut rest = Vec::new();
    for argument in arguments {
        match argument {
            Expr::Assign(assign) if is_locale(&assign.left) => {
                if locale.is_some() {
                    return Err(syn::Error::new_spanned(assign.left, "`locale` given twice"));
                }
                locale = Some(*assign.right);
            }
            argument => rest.push(argument),
        }
    }
    if rest.is_empty() {
        return Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "expected a route handler",
        ));
    }
    let handler = rest.remove(0);
    Ok((handler, locale, rest))
}

fn is_locale(expr: &Expr) -> bool {
    matches!(expr, Expr::Path(path) if path.qself.is_none() && path.path.is_ident("locale"))
}
