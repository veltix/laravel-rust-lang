mod check;
mod route;
mod sluggable;
mod translate;

use std::fs;
use std::path::Path;

use proc_macro::{TokenStream, TokenTree};

/// Translates a key, checked at compile time against the source locale.
///
/// ```ignore
/// t!("messages.welcome", name = user.name)
/// t!("messages.apples", count = basket.len())
/// t!("shop::cart.empty")
/// ```
///
/// The source locale comes from the calling crate's `Cargo.toml`:
///
/// ```toml
/// [package.metadata.lang]
/// source_locale = "en"  # default
/// lang_dir = "lang"     # default, relative to the crate root
/// ```
///
/// For keys without a `namespace::` prefix the macro fails to compile when:
/// - the key does not exist in the source locale;
/// - the entry is plural and no `count` is given;
/// - a placeholder in the text (any plural form) has no matching argument;
/// - an argument matches no placeholder.
///
/// Placeholders are compared as whole tokens: `:name_full` needs a `name_full`
/// argument, even though at runtime a lone `name` would fill its prefix.
/// Namespaced keys are not checked.
///
/// Argument values may be any `ToString` type. `count` takes any primitive
/// integer (or a reference to one), saturating into `i64`; it fills `:count`
/// and is never reported as unused.
///
/// Every source-locale file read is embedded with `include_str!`, so editing a
/// file recompiles its callers. A newly created file is only noticed on the
/// next rebuild of the calling crate.
#[proc_macro]
pub fn t(input: TokenStream) -> TokenStream {
    translate::expand(input.into()).into()
}

/// Builds a route's URL, in the current locale for a handler registered in
/// `laravel_rust_lang::routing::LocalizedRoutes::localized`.
///
/// Takes the framework's `route!` arguments, plus an optional `locale = expr` in any position
/// that picks the URL's locale. Other handlers get the framework's URL. Import it explicitly,
/// so it wins over the prelude's glob import of the framework's macro:
///
/// ```ignore
/// use laravel::prelude::*;
/// use laravel_rust_lang::{redirect, route};
///
/// route!(products::show, 5)?;                   // `/tooted/5` in `et`, `/en/products/5` in `en`
/// route!(products::show, 5, locale = "en")?;    // `/en/products/5`
/// route!(products::show, product = 5, tab = "x")?;
/// ```
///
/// Returns `laravel::Result<String>`, failing for a locale with no localized URL. A route
/// parameter named `locale` is passed as `r#locale = value`.
#[proc_macro]
pub fn route(input: TokenStream) -> TokenStream {
    route::expand(input.into(), "__route").into()
}

/// Builds a `laravel::http::Redirect` to a route, as [`route!`] builds its URL.
///
/// ```ignore
/// redirect!(products::index)
/// redirect!(products::show, 5, locale = "en").with("status", "Saved!")
/// ```
///
/// When the URL can't be built, the response is that error, as with `Redirect::route`.
#[proc_macro]
pub fn redirect(input: TokenStream) -> TokenStream {
    route::expand(input.into(), "__redirect").into()
}

/// Gives a model a URL slug per language, made from a translatable column.
///
/// Place it above `#[model]`, which it adds `hooks` to:
///
/// ```ignore
/// use laravel::model::model;
/// use laravel_rust_lang::{Translations, sluggable};
///
/// #[sluggable(from = title)]
/// #[model]
/// pub struct Post {
///     pub id: i64,
///     pub title: Translations,
///     pub slug: Translations,
/// }
/// ```
///
/// Options:
/// - `from = <field>`: the `Translations` field the slugs are made from (required).
/// - `to = <field>`: the `Translations` field that holds the slugs (default `slug`).
/// - `on_update = keep | regenerate`: `keep` (the default) only fills languages without a slug;
///   `regenerate` also remakes the slug of each language whose source text changed.
/// - `param = "<route parameter>"`: the route parameter that holds the slug (default: the model's
///   route parameter, such as `post`).
/// - `fallback = "post"`: the text whose slug a language gets when its source text has no letters
///   or digits, such as a title of `"!!!"`; later ones get `post-2`, `post-3`… Without it, that
///   language gets no slug.
/// - `reserved = ["create", "uus"]`: words a generated slug never equals, compared
///   case-insensitively after slugifying; a title of `"Create"` gets `create-2`. Slugs set
///   explicitly are stored as given.
///
/// A model with its own `#[model(hooks)]` can't use it: implement
/// `laravel_rust_lang::slug::Sluggable` and call `generate_on_create` and `generate_on_update`
/// from the hooks instead.
#[proc_macro_attribute]
pub fn sluggable(args: TokenStream, input: TokenStream) -> TokenStream {
    sluggable::expand(args.into(), input.into()).into()
}

/// Embeds every `.json` file under a directory (relative to the calling crate's
/// `CARGO_MANIFEST_DIR`) as a `laravel_rust_lang::LangFiles`.
#[proc_macro]
pub fn lang_files(input: TokenStream) -> TokenStream {
    match expand(input) {
        Ok(output) => output,
        Err(message) => format!("compile_error!({message:?})").parse().unwrap(),
    }
}

fn expand(input: TokenStream) -> Result<TokenStream, String> {
    let literal = input
        .into_iter()
        .find_map(|token| match token {
            TokenTree::Literal(literal) => Some(literal.to_string()),
            _ => None,
        })
        .ok_or("lang_files! expects a directory path string literal")?;
    let relative = literal
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or("lang_files! expects a plain string literal")?;

    let manifest = std::env::var("CARGO_MANIFEST_DIR").map_err(|_| "CARGO_MANIFEST_DIR is not set")?;
    let root = Path::new(&manifest).join(relative);
    if !root.is_dir() {
        return Err(format!("lang_files!: directory `{}` does not exist", root.display()));
    }

    let mut files = Vec::new();
    collect(&root, "", &mut files).map_err(|error| format!("lang_files!: {error}"))?;
    files.sort();

    let entries: String = files
        .iter()
        .map(|path| {
            let absolute = root.join(path);
            format!("({path:?}, include_str!({:?})),", absolute.display().to_string())
        })
        .collect();
    Ok(format!("::laravel_rust_lang::LangFiles(&[{entries}])").parse().unwrap())
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<String>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            collect(&path, &relative, files)?;
        } else if path.extension().is_some_and(|extension| extension == "json") {
            files.push(relative);
        }
    }
    Ok(())
}
