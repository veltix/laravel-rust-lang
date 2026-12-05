use std::collections::BTreeSet;
use std::path::PathBuf;

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{Expr, Ident, LitStr, Token};

use crate::check::{self, Entry};

struct Input {
    key: LitStr,
    args: Vec<(Ident, String, Expr)>,
    count: Option<Expr>,
}

impl Parse for Input {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let key: LitStr = input.parse()?;
        let mut args: Vec<(Ident, String, Expr)> = Vec::new();
        let mut count = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let ident = Ident::parse_any(input)?;
            input.parse::<Token![=]>()?;
            let value: Expr = input.parse()?;
            let name = ident.unraw().to_string().to_ascii_lowercase();
            if name == "count" && count.is_none() {
                count = Some(value);
            } else if name == "count" || args.iter().any(|(_, existing, _)| *existing == name) {
                return Err(syn::Error::new(
                    ident.span(),
                    format!("argument `{name}` is given twice"),
                ));
            } else {
                args.push((ident, name, value));
            }
        }
        Ok(Self { key, args, count })
    }
}

pub(crate) fn expand(input: TokenStream) -> TokenStream {
    let input: Input = match syn::parse2(input) {
        Ok(input) => input,
        Err(error) => return error.to_compile_error(),
    };
    let files = if input.key.value().contains("::") {
        Vec::new()
    } else {
        match check(&input) {
            Ok(files) => files,
            Err(error) => return error.to_compile_error(),
        }
    };

    let includes = files.iter().map(|file| {
        let file = file.display().to_string();
        quote!(
            const _: &str = include_str!(#file);
        )
    });
    let key = &input.key;
    let params = input.args.iter().map(|(ident, name, value)| {
        let name = LitStr::new(name, ident.span());
        quote!((#name, ::std::string::ToString::to_string(&#value)))
    });
    let count = match &input.count {
        Some(value) => {
            quote_spanned!(value.span()=> ::core::option::Option::Some(::laravel_rust_lang::__count(#value)))
        }
        None => quote!(::core::option::Option::None),
    };
    quote! {{
        #(#includes)*
        ::laravel_rust_lang::__translate(#key, &[#(#params),*], #count)
    }}
}

/// Returns the source files read, for rebuild tracking.
fn check(input: &Input) -> syn::Result<Vec<PathBuf>> {
    let key = input.key.value();
    let span = input.key.span();
    // trybuild compiles UI tests in a generated crate that lacks our metadata.
    let manifest_dir = std::env::var("LARAVEL_RUST_LANG_MANIFEST_DIR")
        .or_else(|_| std::env::var("CARGO_MANIFEST_DIR"))
        .map_err(|_| syn::Error::new(span, "CARGO_MANIFEST_DIR is not set"))?;
    let source = check::load(manifest_dir.as_ref()).map_err(|message| syn::Error::new(span, message))?;

    let Some(entry) = source.entries.get(&key) else {
        let mut message = format!("translation key `{key}` does not exist in `{}`", source.locale);
        if source.files.is_empty() {
            message.push_str(&format!(" (no files found in `{}`)", source.dir.display()));
        }
        return Err(syn::Error::new(span, message));
    };

    let mut errors: Vec<syn::Error> = Vec::new();
    let plural = matches!(entry, Entry::Plural(_));
    if plural && input.count.is_none() {
        errors.push(syn::Error::new(
            span,
            format!("`{key}` is a plural entry and needs `count`"),
        ));
    }

    let placeholders = entry.placeholders();
    let supplied: BTreeSet<&str> = input
        .args
        .iter()
        .map(|(_, name, _)| name.as_str())
        .chain(input.count.as_ref().map(|_| "count"))
        .collect();
    for name in &placeholders {
        let covered_by_plural_error = plural && name == "count";
        if !supplied.contains(name.as_str()) && !covered_by_plural_error {
            errors.push(syn::Error::new(span, format!("`{key}` needs `:{name}`")));
        }
    }
    for (ident, name, _) in &input.args {
        if !placeholders.contains(name) {
            errors.push(syn::Error::new(
                ident.span(),
                format!("`{key}` has no `:{name}` placeholder for this argument"),
            ));
        }
    }

    match errors.into_iter().reduce(|mut all, error| {
        all.combine(error);
        all
    }) {
        Some(error) => Err(error),
        None => Ok(source.files),
    }
}
