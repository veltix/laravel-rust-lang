use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use laravel::console::{Console, command};
use regex::Regex;

use super::{json_files, project};
use crate::catalog::{self, LangFiles, parse_file};
use crate::format::{Entry, placeholders};

const LIST_LIMIT: usize = 20;
/// Application code lives here; a workspace's other packages and tests don't count as usage.
const SCANNED_DIRS: [&str; 2] = ["src", "resources"];
const SKIPPED_DIRS: [&str; 6] = ["node_modules", "target", "vendor", "dist", ".git", "storage"];
const FRONTEND_EXTENSIONS: [&str; 6] = ["ts", "tsx", "js", "jsx", "vue", "svelte"];
/// Files whose keys the framework or this package reads itself.
const FRAMEWORK_FILES: [&str; 4] = ["validation", "routes", "auth", "translations"];

/// A titled list of findings. `items` holds at most the first 20 of `total`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub title: String,
    pub total: usize,
    pub items: Vec<String>,
}

impl Group {
    fn new(title: String, mut items: Vec<String>) -> Option<Self> {
        let total = items.len();
        items.truncate(LIST_LIMIT);
        (total > 0).then_some(Self { title, total, items })
    }
}

/// What `lang:check` found.
#[derive(Debug, Default)]
pub struct Report {
    pub errors: Vec<Group>,
    pub warnings: Vec<Group>,
    /// Source-locale keys nothing references, in full.
    pub unused: Vec<String>,
}

impl Report {
    #[must_use]
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    fn error(&mut self, title: String, items: Vec<String>) {
        self.errors.extend(Group::new(title, items));
    }

    fn warning(&mut self, title: String, items: Vec<String>) {
        self.warnings.extend(Group::new(title, items));
    }
}

/// Where translation keys are used in the application.
#[derive(Default)]
struct Usage {
    /// Keys the frontend and templates pass literally, with the first file using each.
    literal: BTreeMap<String, String>,
    /// Keys Rust code uses: `t!` keys are compile-checked, `get`/`choice`/`has` keys only count as used.
    rust: BTreeSet<String>,
    /// Leading text of `` t(`prefix.${x}`) `` calls: every key under it counts as used.
    prefixes: BTreeSet<String>,
    /// Rust files with `route!`/`redirect!` but no `laravel_rust_lang` import of them.
    unlocalized_routes: Vec<String>,
}

impl Usage {
    fn add_prefix(&mut self, prefix: &str) {
        if !prefix.is_empty() {
            self.prefixes.insert(prefix.to_owned());
        }
    }
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

static FRONTEND_CALL: LazyLock<Regex> = LazyLock::new(|| {
    regex(r#"(?:^|[^\w$])(?:\$t|\$choice|t|choice)\(\s*(?:'([^'\\\n]*)'|"([^"\\\n]*)"|`([^`\\]*)`)\s*(\S?)"#)
});
static TEMPLATE_CALL: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"(?:^|[^\w$])t\(\s*(?:'([^'\\\n]*)'|"([^"\\\n]*)")\s*(\S?)"#));
static RUST_CALL: LazyLock<Regex> = LazyLock::new(|| {
    regex(r#"(?:(?:^|[^\w])t!|(?:\blaravel_rust_lang|\blang)::(?:get|choice|has))\s*\(\s*"([^"\\\n]*)""#)
});
static LANG_IMPORT: LazyLock<Regex> = LazyLock::new(|| regex(r"use\s+laravel_rust_lang::[^;]*;"));

/// `route!` or `redirect!`: a call of it, and its name as a word in an import.
struct UrlMacro {
    name: &'static str,
    call: Regex,
    word: Regex,
}

static URL_MACROS: LazyLock<[UrlMacro; 2]> = LazyLock::new(|| {
    ["route", "redirect"].map(|name| UrlMacro {
        name,
        call: regex(&format!(r"(?:^|[^\w:]){name}!\s*\(")),
        word: regex(&format!(r"\b{name}\b")),
    })
});

fn scan(root: &Path) -> Usage {
    let mut usage = Usage::default();
    let mut files = Vec::new();
    for dir in SCANNED_DIRS {
        walk(root, &root.join(dir), &mut files);
    }
    for file in files {
        let relative = file.strip_prefix(root).unwrap_or(&file).display().to_string();
        let extension = file.extension().and_then(|e| e.to_str()).unwrap_or_default();
        let scanner: fn(&str, &str, &mut Usage) = match extension {
            "rs" => scan_rust,
            "html" if relative.starts_with("resources/views") => {
                |file, text, usage| scan_calls(&TEMPLATE_CALL, file, text, usage)
            }
            ext if FRONTEND_EXTENSIONS.contains(&ext) => {
                |file, text, usage| scan_calls(&FRONTEND_CALL, file, text, usage)
            }
            _ => continue,
        };
        if let Ok(text) = fs::read_to_string(&file) {
            scanner(&relative, &text, &mut usage);
        }
    }
    usage
}

/// Collects the files under `dir`. Symlinks aren't followed, so a link back up the tree can't loop.
fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries
        .flatten()
        .filter_map(|entry| Some((entry.path(), entry.file_type().ok()?)))
        .collect();
    entries.sort_by(|(a, _), (b, _)| a.cmp(b));
    for (path, file_type) in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if file_type.is_dir() {
            if !SKIPPED_DIRS.contains(&name) && path != root.join("public/build") {
                walk(root, &path, out);
            }
        } else if file_type.is_file() {
            out.push(path);
        }
    }
}

/// A literal followed by `,` or `)` is a whole key; anything else (`+`, `~`, ...) makes it a prefix.
fn scan_calls(pattern: &Regex, file: &str, text: &str, usage: &mut Usage) {
    for call in pattern.captures_iter(text) {
        let last = call.len() - 1;
        let Some(key) = (1..last).find_map(|group| call.get(group)).map(|m| m.as_str()) else {
            continue;
        };
        let after = call.get(last).map_or("", |m| m.as_str());
        if let Some((prefix, _)) = key.split_once("${") {
            usage.add_prefix(prefix);
        } else if after == "," || after == ")" {
            usage.literal.entry(key.to_owned()).or_insert_with(|| file.to_owned());
        } else {
            usage.add_prefix(key);
        }
    }
}

fn scan_rust(file: &str, text: &str, usage: &mut Usage) {
    for call in RUST_CALL.captures_iter(text) {
        usage.rust.insert(call[1].to_owned());
    }
    if !text.contains("use laravel::prelude::*") {
        return;
    }
    let imports: Vec<&str> = LANG_IMPORT.find_iter(text).map(|m| m.as_str()).collect();
    let unimported: Vec<&str> = URL_MACROS
        .iter()
        .filter(|url_macro| {
            url_macro.call.is_match(text)
                && !imports
                    .iter()
                    .any(|import| url_macro.word.is_match(import) || import.contains('*'))
        })
        .map(|url_macro| url_macro.name)
        .collect();
    if !unimported.is_empty() {
        let macros = unimported
            .iter()
            .map(|name| format!("{name}!"))
            .collect::<Vec<_>>()
            .join(", ");
        let imports = match unimported.as_slice() {
            [only] => (*only).to_owned(),
            several => format!("{{{}}}", several.join(", ")),
        };
        usage.unlocalized_routes.push(format!(
            "{file}: `{macros}` resolves to the framework's macro, which builds URLs without the locale prefix. \
             Add `use laravel_rust_lang::{imports};` for localized routes."
        ));
    }
}

type Entries = BTreeMap<String, Entry>;

fn entry_placeholders(entry: &Entry) -> BTreeSet<String> {
    match entry {
        Entry::Text(text) => placeholders(text),
        Entry::Plural(forms) => forms.values().flat_map(|form| placeholders(form)).collect(),
    }
}

fn format_placeholders(names: &BTreeSet<String>) -> String {
    if names.is_empty() {
        return "none".into();
    }
    names
        .iter()
        .map(|name| format!(":{name}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every locale's flattened keys, from `{locale}.json` and `{locale}/…` in `lang_dir` (not `vendor/`).
fn load_locales(lang_dir: &Path, report: &mut Report) -> BTreeMap<String, Entries> {
    let mut files = Vec::new();
    if lang_dir.is_dir() {
        let _ = json_files(lang_dir, "", &mut files);
    }
    let mut locales: BTreeMap<String, Entries> = BTreeMap::new();
    let mut invalid = Vec::new();
    for file in files.into_iter().filter(|file| !file.starts_with("vendor/")) {
        let Ok(contents) = fs::read_to_string(lang_dir.join(&file)) else {
            continue;
        };
        match parse_file(&file, &contents, None) {
            Ok(parsed) => locales.entry(parsed.locale).or_default().extend(parsed.entries),
            Err(message) => invalid.push(message),
        }
    }
    report.error("Invalid language files".into(), invalid);
    locales
}

/// Checks the application at `root` against its source locale. `configured` lists the locales the
/// application is set up to serve; each needs language files. Locales found in the language
/// directory are checked either way.
pub fn check(root: &Path, configured: &[String]) -> Result<Report, String> {
    let project = project(root)?;
    let source = project.source_locale.as_str();
    let mut report = Report::default();
    let mut locales = load_locales(&project.lang_dir, &mut report);
    let usage = scan(root);

    let missing_files: Vec<String> = configured
        .iter()
        .filter(|locale| !locales.contains_key(*locale))
        .map(|locale| format!("`{locale}` has no language files in {}", project.lang_dir.display()))
        .collect();
    report.error("Configured locales without language files".into(), missing_files);

    let Some(source_entries) = locales.remove(source) else {
        report.error(
            "Source locale without language files".into(),
            vec![format!(
                "`{source}` has no language files in {}",
                project.lang_dir.display()
            )],
        );
        return Ok(report);
    };

    let unknown: Vec<String> = usage
        .literal
        .iter()
        .filter(|(key, _)| !key.contains("::") && !source_entries.contains_key(*key))
        .map(|(key, file)| format!("`{key}` ({file})"))
        .collect();
    report.error(
        format!("Keys used but missing from the source locale `{source}`"),
        unknown,
    );

    for (locale, entries) in &locales {
        let differing: Vec<String> = entries
            .iter()
            .filter_map(|(key, entry)| {
                let expected = entry_placeholders(source_entries.get(key)?);
                let found = entry_placeholders(entry);
                (expected != found).then(|| {
                    format!(
                        "`{key}`: `{source}` has {}, `{locale}` has {}",
                        format_placeholders(&expected),
                        format_placeholders(&found)
                    )
                })
            })
            .collect();
        report.error(
            format!("Placeholders differing from `{source}` in `{locale}`"),
            differing,
        );
    }

    for (locale, entries) in &locales {
        let missing: Vec<String> = source_entries
            .keys()
            .filter(|key| !entries.contains_key(*key))
            .cloned()
            .collect();
        report.warning(format!("Keys missing in `{locale}`"), missing);
    }
    report.warning(
        "Routes without the localized macros".into(),
        usage.unlocalized_routes.clone(),
    );
    check_vendor_overrides(&project.lang_dir, source, &mut report);

    report.unused = source_entries
        .keys()
        .filter(|key| !is_used(key, &usage))
        .cloned()
        .collect();
    Ok(report)
}

/// Checks the application's overrides in `lang/vendor/{namespace}/` of the packages registered in
/// this process against the package's own files: each key needs to be one the package has, with
/// the placeholders of the package's entry in that locale, else in the source locale.
fn check_vendor_overrides(lang_dir: &Path, source: &str, report: &mut Report) {
    let mut invalid = Vec::new();
    let mut unknown = Vec::new();
    let mut differing = Vec::new();
    for (namespace, files) in catalog::namespaces() {
        let dir = lang_dir.join("vendor").join(namespace);
        let mut overrides = Vec::new();
        if !dir.is_dir() || json_files(&dir, "", &mut overrides).is_err() {
            continue;
        }
        let package = package_entries(namespace, files);
        for file in overrides {
            let Ok(contents) = fs::read_to_string(dir.join(&file)) else {
                continue;
            };
            let parsed = match parse_file(&file, &contents, Some(namespace)) {
                Ok(parsed) => parsed,
                Err(message) => {
                    invalid.push(format!("vendor/{namespace}/{message}"));
                    continue;
                }
            };
            let original = |key: &str| {
                package
                    .get(&parsed.locale)
                    .and_then(|entries| entries.get(key))
                    .or_else(|| package.get(source)?.get(key))
            };
            let mut keys: Vec<&String> = parsed.entries.keys().collect();
            keys.sort();
            for key in keys {
                let Some(original) = original(key) else {
                    unknown.push(format!("`{key}` (vendor/{namespace}/{file})"));
                    continue;
                };
                let expected = entry_placeholders(original);
                let found = entry_placeholders(&parsed.entries[key]);
                if expected != found {
                    differing.push(format!(
                        "`{key}`: the package has {}, `{}` has {}",
                        format_placeholders(&expected),
                        parsed.locale,
                        format_placeholders(&found)
                    ));
                }
            }
        }
    }
    report.error("Invalid package overrides".into(), invalid);
    report.warning("Package overrides of keys the package doesn't have".into(), unknown);
    report.warning(
        "Package overrides with placeholders differing from the package".into(),
        differing,
    );
}

/// A package's embedded files, flattened by locale. Files that don't parse fail at boot instead.
fn package_entries(namespace: &str, files: LangFiles) -> BTreeMap<String, Entries> {
    let mut locales: BTreeMap<String, Entries> = BTreeMap::new();
    for (path, contents) in files.0 {
        if let Ok(parsed) = parse_file(path, contents, Some(namespace)) {
            locales.entry(parsed.locale).or_default().extend(parsed.entries);
        }
    }
    locales
}

fn is_used(key: &str, usage: &Usage) -> bool {
    let first = key.split('.').next().unwrap_or(key);
    FRAMEWORK_FILES.contains(&first)
        || usage.literal.contains_key(key)
        || usage.rust.contains(key)
        || usage.prefixes.iter().any(|prefix| key.starts_with(prefix.as_str()))
}

/// The locales the application is configured for: `--locales`, else `LANG_LOCALES` from the
/// environment, else from the application's `.env`. Empty when none is set.
fn configured_locales(root: &Path, option: Option<&str>) -> Vec<String> {
    let value = option
        .map(str::to_owned)
        .or_else(|| std::env::var("LANG_LOCALES").ok())
        .or_else(|| {
            let dotenv = fs::read_to_string(root.join(".env")).ok()?;
            dotenv.lines().find_map(|line| {
                let value = line.trim().strip_prefix("LANG_LOCALES=")?;
                Some(value.trim().trim_matches(['"', '\'']).to_owned())
            })
        });
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|locale| !locale.is_empty())
        .map(str::to_owned)
        .collect()
}

fn render(console: &mut Console, report: &Report, show_unused: bool) {
    let write = |console: &mut Console, group: &Group| {
        let mut body: Vec<String> = group.items.iter().map(|item| format!("- {item}")).collect();
        if group.total > group.items.len() {
            body.push(format!("... and {} more", group.total - group.items.len()));
        }
        console.note(format!("{} ({})", group.title, group.total), body.join("\n"));
    };
    if !report.errors.is_empty() {
        console.error("Errors");
        report.errors.iter().for_each(|group| write(console, group));
    }
    if !report.warnings.is_empty() {
        console.warn("Warnings");
        report.warnings.iter().for_each(|group| write(console, group));
    }
    if show_unused {
        let items = report.unused.iter().map(|key| format!("- {key}")).collect::<Vec<_>>();
        if !items.is_empty() {
            console.note(format!("Unused keys ({})", items.len()), items.join("\n"));
        }
    } else if !report.unused.is_empty() {
        let count = report.unused.len();
        let plural = if count == 1 { "" } else { "s" };
        console.info(format!("{count} unused key{plural}. Run with --unused to list them."));
    }
}

/// Check language files, translation keys in use, and locale consistency.
#[command("lang:check")]
pub async fn check_command(
    /// The application root, where Cargo.toml is.
    #[arg(long, default_value = ".")]
    path: PathBuf,
    /// The locales the application serves, comma separated. Defaults to LANG_LOCALES.
    #[arg(long)]
    locales: Option<String>,
    /// List the source-locale keys nothing references.
    #[arg(long)]
    unused: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let configured = configured_locales(&path, locales.as_deref());
    match check(&path, &configured) {
        Ok(report) => {
            render(console, &report, unused);
            if report.has_errors() {
                console.error("Found problems that need fixing.");
                Ok(1)
            } else {
                console.info(if report.warnings.is_empty() {
                    "No problems found."
                } else {
                    "No errors."
                });
                Ok(0)
            }
        }
        Err(message) => {
            console.error(message);
            Ok(1)
        }
    }
}
