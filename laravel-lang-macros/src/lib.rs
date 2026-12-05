mod check;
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

/// Embeds every `.json` file under a directory (relative to the calling crate's
/// `CARGO_MANIFEST_DIR`) as a `laravel_lang::LangFiles`.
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
    Ok(format!("::laravel_lang::LangFiles(&[{entries}])").parse().unwrap())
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
