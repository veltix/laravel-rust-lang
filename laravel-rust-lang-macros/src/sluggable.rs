use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, Ident, ItemStruct, LitStr, Meta, MetaNameValue, Token};

const USAGE: &str = "`#[sluggable(from = title)]` goes on a model, above `#[model]`";

/// The options of `#[sluggable(from = title, to = slug, on_update = keep, param = "post",
/// fallback = "post", reserved = ["create"])]`.
struct Options {
    from: Ident,
    to: Ident,
    regenerate: bool,
    param: Option<LitStr>,
    fallback: Option<LitStr>,
    reserved: Option<Vec<LitStr>>,
}

/// Expands `#[sluggable(..)]`: adds `hooks` to the `#[model]` below it, and implements `Hooks`
/// and `Sluggable` for the model.
pub fn expand(args: TokenStream, input: TokenStream) -> TokenStream {
    match expand_struct(args, input.clone()) {
        Ok(output) => output,
        Err(error) => {
            let error = error.to_compile_error();
            quote!(#error #input)
        }
    }
}

fn expand_struct(args: TokenStream, input: TokenStream) -> syn::Result<TokenStream> {
    let options = parse_options(args)?;
    let mut item: ItemStruct = syn::parse2(input).map_err(|error| syn::Error::new(error.span(), USAGE))?;
    let fields: Vec<&Ident> = item.fields.iter().filter_map(|field| field.ident.as_ref()).collect();

    if fields.iter().any(|field| *field == "__connection") {
        return Err(syn::Error::new(
            Span::call_site(),
            "`#[sluggable]` must come before `#[model]`: move `#[sluggable(..)]` above `#[model]`, which it adds \
             `hooks` to",
        ));
    }
    for field in [&options.from, &options.to] {
        if !fields.contains(&field) {
            return Err(syn::Error::new_spanned(
                field,
                format!("the model has no field named `{field}`"),
            ));
        }
    }

    let model = item
        .attrs
        .iter_mut()
        .find(|attribute| is_model(attribute))
        .ok_or_else(|| syn::Error::new(item.ident.span(), format!("{USAGE}; no `#[model]` follows it")))?;
    add_hooks(model)?;

    let name = &item.ident;
    let Options {
        from,
        to,
        regenerate,
        param,
        fallback,
        reserved,
    } = &options;
    let on_update = if *regenerate { quote!(Regenerate) } else { quote!(Keep) };
    let parameter = param
        .as_ref()
        .map(|param| quote!(const SLUG_PARAMETER: &'static str = #param;));
    let fallback = fallback.as_ref().map(|fallback| {
        quote!(const SLUG_FALLBACK: ::core::option::Option<&'static str> = ::core::option::Option::Some(#fallback);)
    });
    let reserved = reserved
        .as_ref()
        .map(|words| quote!(const RESERVED_SLUGS: &'static [&'static str] = &[#(#words),*];));

    Ok(quote! {
        #item

        impl ::laravel_rust_lang::slug::Sluggable for #name {
            const ON_UPDATE: ::laravel_rust_lang::slug::OnUpdate = ::laravel_rust_lang::slug::OnUpdate::#on_update;
            #parameter
            #fallback
            #reserved

            fn source() -> ::laravel_rust_lang::__laravel::model::Column<Self, ::laravel_rust_lang::Translations> {
                #name::#from
            }

            fn slug() -> ::laravel_rust_lang::__laravel::model::Column<Self, ::laravel_rust_lang::Translations> {
                #name::#to
            }

            fn slugs(&self) -> &::laravel_rust_lang::Translations {
                &self.#to
            }

            fn slugs_mut(&mut self) -> &mut ::laravel_rust_lang::Translations {
                &mut self.#to
            }
        }

        impl ::laravel_rust_lang::__laravel::model::Hooks for #name {
            async fn creating(
                draft: &mut ::laravel_rust_lang::__laravel::model::Draft<Self>,
            ) -> ::laravel_rust_lang::__laravel::Result<()> {
                ::laravel_rust_lang::slug::generate_on_create(draft).await
            }

            async fn updating(
                &mut self,
                changes: &::laravel_rust_lang::__laravel::model::Changes<Self>,
            ) -> ::laravel_rust_lang::__laravel::Result<()> {
                ::laravel_rust_lang::slug::generate_on_update(self, changes).await
            }
        }
    })
}

fn parse_options(args: TokenStream) -> syn::Result<Options> {
    let mut from = None;
    let mut to = None;
    let mut regenerate = false;
    let mut param = None;
    let mut fallback = None;
    let mut reserved = None;
    for option in Punctuated::<MetaNameValue, Token![,]>::parse_terminated.parse2(args)? {
        let key = option.path.get_ident().map(ToString::to_string).unwrap_or_default();
        match key.as_str() {
            "from" => from = Some(ident(&option.value, "from")?),
            "to" => to = Some(ident(&option.value, "to")?),
            "on_update" => {
                regenerate = match ident(&option.value, "on_update")?.to_string().as_str() {
                    "keep" => false,
                    "regenerate" => true,
                    _ => {
                        return Err(syn::Error::new_spanned(
                            &option.value,
                            "`on_update` is `keep` or `regenerate`",
                        ));
                    }
                };
            }
            "param" => match &option.value {
                Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(value),
                    ..
                }) => param = Some(value.clone()),
                value => {
                    return Err(syn::Error::new_spanned(
                        value,
                        "`param` takes a string, as `param = \"post\"`",
                    ));
                }
            },
            "fallback" => {
                fallback = Some(word(
                    &option.value,
                    "`fallback` takes a non-empty string, as `fallback = \"post\"`",
                )?)
            }
            "reserved" => reserved = Some(words(&option.value)?),
            _ => {
                return Err(syn::Error::new_spanned(
                    &option.path,
                    "`#[sluggable]` takes `from`, `to`, `on_update`, `param`, `fallback` and `reserved`",
                ));
            }
        }
    }
    let from = from.ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            "`#[sluggable]` needs the column to make slugs from, as `#[sluggable(from = title)]`",
        )
    })?;
    let to = to.unwrap_or_else(|| Ident::new("slug", Span::call_site()));
    Ok(Options {
        from,
        to,
        regenerate,
        param,
        fallback,
        reserved,
    })
}

/// A non-empty string literal.
fn word(value: &Expr, message: &str) -> syn::Result<LitStr> {
    match value {
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(text),
            ..
        }) if !text.value().trim().is_empty() => Ok(text.clone()),
        value => Err(syn::Error::new_spanned(value, message)),
    }
}

/// An array of non-empty string literals, as `["create", "uus"]`.
fn words(value: &Expr) -> syn::Result<Vec<LitStr>> {
    const MESSAGE: &str = "`reserved` takes a list of non-empty strings, as `reserved = [\"create\", \"uus\"]`";
    let Expr::Array(array) = value else {
        return Err(syn::Error::new_spanned(value, MESSAGE));
    };
    array.elems.iter().map(|element| word(element, MESSAGE)).collect()
}

fn ident(value: &Expr, option: &str) -> syn::Result<Ident> {
    match value {
        Expr::Path(path) if path.qself.is_none() => {
            path.path.get_ident().cloned().ok_or_else(|| {
                syn::Error::new_spanned(value, format!("`{option}` takes a name, as `{option} = title`"))
            })
        }
        value => Err(syn::Error::new_spanned(
            value,
            format!("`{option}` takes a name, as `{option} = title`"),
        )),
    }
}

fn is_model(attribute: &Attribute) -> bool {
    attribute
        .path()
        .segments
        .last()
        .is_some_and(|segment| segment.ident == "model")
}

/// Turns `#[model]` into `#[model(hooks)]`, and `#[model(..)]` into `#[model(.., hooks)]`.
fn add_hooks(attribute: &mut Attribute) -> syn::Result<()> {
    let path = attribute.path().clone();
    let options = match &attribute.meta {
        Meta::Path(_) => Punctuated::<Meta, Token![,]>::new(),
        Meta::List(list) => Punctuated::<Meta, Token![,]>::parse_terminated.parse2(list.tokens.clone())?,
        Meta::NameValue(meta) => return Err(syn::Error::new(meta.span(), USAGE)),
    };
    if let Some(hooks) = options.iter().find(|option| option.path().is_ident("hooks")) {
        return Err(syn::Error::new_spanned(
            hooks,
            "`#[sluggable]` implements `Hooks` itself; for a model with its own hooks, drop `#[sluggable]`, \
             implement `laravel_rust_lang::slug::Sluggable` by hand, and call \
             `laravel_rust_lang::slug::generate_on_create` and `generate_on_update` from your hooks",
        ));
    }
    let options = options.iter().map(ToTokens::to_token_stream);
    *attribute = syn::parse_quote!(#[#path(#(#options,)* hooks)]);
    Ok(())
}
