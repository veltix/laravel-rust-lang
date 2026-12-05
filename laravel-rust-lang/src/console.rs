use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use laravel::console::{Console, command};

mod check;

pub use check::{Group, Report, check};

const DEFAULT_SOURCE_LOCALE: &str = "en";
const DEFAULT_LANG_DIR: &str = "lang";

/// The files a command wrote and the ones it left alone, relative to the language directory.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub created: Vec<String>,
    pub skipped: Vec<String>,
}

struct Project {
    source_locale: String,
    lang_dir: PathBuf,
}

/// Reads `[package.metadata.lang]` from the Cargo.toml in `root`, as `t!` does at compile time.
fn project(root: &Path) -> Result<Project, String> {
    let manifest = root.join("Cargo.toml");
    let contents =
        fs::read_to_string(&manifest).map_err(|error| format!("Can't read {}: {error}", manifest.display()))?;
    let manifest: toml::Table = contents
        .parse()
        .map_err(|error| format!("Can't parse {}: {error}", manifest.display()))?;
    let lang = manifest
        .get("package")
        .and_then(|package| package.get("metadata"))
        .and_then(|metadata| metadata.get("lang"));
    let setting = |key: &str, default: &str| {
        lang.and_then(|lang| lang.get(key))
            .and_then(toml::Value::as_str)
            .unwrap_or(default)
            .to_owned()
    };
    Ok(Project {
        source_locale: setting("source_locale", DEFAULT_SOURCE_LOCALE),
        lang_dir: root.join(setting("lang_dir", DEFAULT_LANG_DIR)),
    })
}

fn check_locale(locale: &str) -> Result<(), String> {
    if locale.is_empty() {
        return Err("The locale can't be empty.".into());
    }
    if locale.contains('/') || locale.contains('\\') || locale.starts_with('.') {
        return Err(format!("The locale `{locale}` isn't a valid locale name."));
    }
    Ok(())
}

/// Writes `contents` to `path` unless a file is already there (or `overwrite`).
fn write_new(path: &Path, contents: &str, overwrite: bool) -> io::Result<bool> {
    if path.exists() && !overwrite {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)?;
    Ok(true)
}

/// Every `.json` file under `dir`, as `/`-separated paths relative to it, sorted.
fn json_files(dir: &Path, prefix: &str, out: &mut Vec<String>) -> io::Result<()> {
    let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if entry.file_type()?.is_dir() {
            json_files(&entry.path(), &relative, out)?;
        } else if relative.ends_with(".json") {
            out.push(relative);
        }
    }
    Ok(())
}

/// Creates `locale`'s files as copies of the source locale's, so every key starts with its source text.
pub fn add_locale(root: &Path, locale: &str) -> Result<Outcome, String> {
    check_locale(locale)?;
    let project = project(root)?;
    if locale == project.source_locale {
        return Err(format!("`{locale}` is the source locale."));
    }
    let source = &project.source_locale;
    let mut sources = Vec::new();
    let flat = format!("{source}.json");
    if project.lang_dir.join(&flat).is_file() {
        sources.push(flat);
    }
    let folder = project.lang_dir.join(source);
    if folder.is_dir() {
        let mut files = Vec::new();
        json_files(&folder, source, &mut files).map_err(|error| error.to_string())?;
        sources.extend(
            files
                .into_iter()
                .filter(|file| !file.starts_with(&format!("{source}/vendor/"))),
        );
    }
    if sources.is_empty() {
        return Err(format!(
            "No `{source}` language files found in {}.",
            project.lang_dir.display()
        ));
    }

    let mut outcome = Outcome::default();
    for file in sources {
        let target = format!("{locale}{}", &file[source.len()..]);
        let contents = fs::read_to_string(project.lang_dir.join(&file)).map_err(|error| format!("{file}: {error}"))?;
        let written = write_new(&project.lang_dir.join(&target), &contents, false)
            .map_err(|error| format!("{target}: {error}"))?;
        if written {
            &mut outcome.created
        } else {
            &mut outcome.skipped
        }
        .push(target);
    }
    Ok(outcome)
}

/// Writes the package's own language files to the application's language directory.
pub fn publish_files(root: &Path, force: bool) -> Result<Outcome, String> {
    let project = project(root)?;
    let mut outcome = Outcome::default();
    for (path, contents) in crate::lang_files!("lang").0 {
        let written =
            write_new(&project.lang_dir.join(path), contents, force).map_err(|error| format!("{path}: {error}"))?;
        if written {
            &mut outcome.created
        } else {
            &mut outcome.skipped
        }
        .push((*path).to_owned());
    }
    Ok(outcome)
}

fn report(console: &mut Console, outcome: &Outcome, lang_dir: &str) {
    for file in &outcome.created {
        console.info(format!("Created {lang_dir}/{file}"));
    }
    for file in &outcome.skipped {
        console.warn(format!("Skipped {lang_dir}/{file} (already exists)"));
    }
}

fn lang_dir_name(root: &Path) -> String {
    project(root)
        .ok()
        .and_then(|project| {
            project
                .lang_dir
                .strip_prefix(root)
                .ok()
                .map(|dir| dir.display().to_string())
        })
        .unwrap_or_else(|| DEFAULT_LANG_DIR.into())
}

/// Create language files for a new locale from the source locale's.
#[command("lang:add")]
pub async fn add(
    /// The locale to add, such as `et` or `pt-BR`.
    locale: String,
    /// The application root, where Cargo.toml is.
    #[arg(long, default_value = ".")]
    path: PathBuf,
    console: &mut Console,
) -> laravel::Result<u8> {
    match add_locale(&path, &locale) {
        Ok(outcome) => {
            report(console, &outcome, &lang_dir_name(&path));
            console.new_line();
            console.line(format!(
                "Next steps: add `{locale}` to LANG_LOCALES, then translate the new files (including routes.json)."
            ));
            Ok(0)
        }
        Err(message) => {
            console.error(message);
            Ok(1)
        }
    }
}

/// Copy the package's language files into the application's language directory.
#[command("lang:publish")]
pub async fn publish(
    /// Overwrite files that already exist.
    #[arg(long)]
    force: bool,
    /// The application root, where Cargo.toml is.
    #[arg(long, default_value = ".")]
    path: PathBuf,
    console: &mut Console,
) -> laravel::Result<u8> {
    match publish_files(&path, force) {
        Ok(outcome) => {
            report(console, &outcome, &lang_dir_name(&path));
            Ok(0)
        }
        Err(message) => {
            console.error(message);
            Ok(1)
        }
    }
}
