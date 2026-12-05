use std::fs;
use std::path::Path;

use proc_macro::{TokenStream, TokenTree};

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
