# laravel-rust-lang

Translations for Laravel for Rust applications:

- JSON language files under `lang/`, embedded in the binary;
- a `t!` macro that checks keys and placeholders at compile time;
- routes served once per locale at translated URLs (`/products/5`, `/tooted/5`, `/en/products/5`), with `hreflang` links and locale-aware `route!` / `redirect!`;
- a language switcher list for Inertia pages and MiniJinja templates;
- translated validation messages and authorization denials;
- dates, numbers, relative times and money formatted for the locale (ICU4X, with matching `Intl` formatters in the npm package);
- `lang:add`, `lang:publish` and `lang:check` commands.

The companion npm package, [`laravel-rust-lang`](https://github.com/veltix/laravel-rust-lang/tree/main/js), translates the same files in React, Vue and Svelte. It isn't on npm yet; its README shows how to install it from a checkout.

The crate also ships an agent skill in `skills/laravel-rust-lang/`: `SKILL.md` and copy-paste language switchers for React, Vue, Svelte and MiniJinja in `references/`. Copy the folder into the application's `.agents/skills/` to let coding agents use it.

## Contents

- [Installation](#installation)
- [Configuration](#configuration)
- [How the locale is chosen](#how-the-locale-is-chosen)
- [Language files](#language-files)
- [Translating in Rust](#translating-in-rust)
- [Localized routes](#localized-routes)
- [URLs: `route!` and `redirect!`](#urls-route-and-redirect)
- [Frontend and language switchers](#frontend-and-language-switchers)
- [Validation messages](#validation-messages)
- [Translatable fields](#translatable-fields)
- [Slugs](#slugs)
- [Domains per language](#domains-per-language)
- [Dates and numbers](#dates-and-numbers)
- [Authorization messages](#authorization-messages)
- [Commands](#commands)
- [Limits and caveats](#limits-and-caveats)
- [Upgrading laravel-rust](#upgrading-laravel-rust)
- [License](#license)

## Installation

The crate isn't on crates.io yet, so depend on the Git repository. Once releases are published, use `laravel-rust-lang = { version = "0.1", features = [...] }` instead.

```toml
[dependencies]
laravel-rust-lang = { git = "https://github.com/veltix/laravel-rust-lang", features = ["inertia", "minijinja"] }

# Where `t!` and the commands find the source language files. These are the defaults.
[package.metadata.lang]
source_locale = "en"
lang_dir = "lang"
```

Features: `inertia` adds `inertia_props` for Inertia pages, `minijinja` adds the template functions.

Register the provider in `src/app.rs`. `lang_files!("lang")` embeds every `.json` file under `lang/` at compile time:

```rust
use laravel::Application;
use laravel_rust_lang::{LangServiceProvider, lang_files};

pub fn create() -> Application {
    Application::configure()
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("lang")));
        })
        // ...
        .create()
}
```

The provider:

- adds `resolve_locale` and `hreflang` to the `web` middleware group, and `resolve_api_locale` to the `api` group;
- registers `GET /locale/{locale}`, the language switch endpoint;
- registers a renderer that translates validation errors, with `web` middleware that flashes the translated errors with the framework's redirect back, and adds `translate_unauthorized`, which translates the `403` "This action is unauthorized." message, to both the `web` and `api` groups;
- adds the MiniJinja functions `t`, `locale`, `locales`, `alternates`, and wraps `route` to build localized URLs;
- adds the `lang:add`, `lang:publish` and `lang:check` commands;
- validates the configuration, the language files and the localized routes at boot. A mistake there stops the application from starting rather than failing a request later.

## Configuration

| Env | Default | Meaning |
| --- | --- | --- |
| `LANG_DEFAULT_LOCALE` | `en` | Locale used when nothing else picks one. Its URLs have no `/{locale}` prefix. |
| `LANG_LOCALES` | `en` | Every supported locale, comma separated, at most 16. The order is the language switcher's order. |
| `LANG_FALLBACK_LOCALE` | `en` | Where a key missing in the current locale is looked up. |
| `LANG_PREFIX_DEFAULT_LOCALE` | `false` | `true` gives the default locale a prefix too (`/et/tooted`). |
| `LANG_DETECT_ON_ROOT` | `true` | A first visit to `/` with a different browser language redirects to that language's home page. |
| `LANG_DOMAINS` | (empty) | `locale=host` pairs, comma separated, serving each language from its own domain (`et=example.ee,en=example.com`). Empty keeps path prefixes. See [Domains per language](#domains-per-language). |
| `LANG_TIMEZONE` | `UTC` | The IANA time zone (`Europe/Tallinn`) dates are shown in. An unknown name stops the application from booting. |
| `LANG_FRONTEND_FILES` | (empty) | App files sent to the frontend, comma separated: a file name such as `messages`, `json` for the flat `{locale}.json`, `ns::file` for a package's file. Empty sends every app file. `routes` and `validation` are never sent. |

Out of the box the application is English only. The examples below use an Estonian site that also has English pages:

```dotenv
LANG_DEFAULT_LOCALE=et
LANG_LOCALES=et,en
LANG_FALLBACK_LOCALE=en
```

The application fails to boot when `LANG_LOCALES` is empty, lists more than 16 locales, repeats a locale, contains an empty locale or one with `/`, or doesn't include the default or fallback locale.

## How the locale is chosen

For a web request, the first match wins:

1. The localized route's URL: `/en/products/5` is English.
2. The locale remembered in the session.
3. The application's `PreferredLocale` hook, if bound.
4. The browser's `Accept-Language` header (`en-US` matches `en`).
5. `LANG_DEFAULT_LOCALE`.

The session is written only by an explicit choice: visiting a locale's own URL, or the `/locale/{locale}` switch endpoint. Negotiation never writes it. A guess stored in the session would stick even after the user changed their browser language or their saved preference; leaving it out lets those changes apply on the next request.

API routes have no session. In domain mode they follow the domain's locale; in path mode they use `Accept-Language`, then the default locale.

To use a signed-in user's saved language, implement `PreferredLocale` (with the `async-trait` crate) and bind it. A locale it returns that isn't in `LANG_LOCALES` is ignored:

```rust
use std::sync::Arc;

use laravel::http::Request;
use laravel_rust_lang::PreferredLocale;

struct UserLanguage;

#[async_trait::async_trait]
impl PreferredLocale for UserLanguage {
    async fn preferred_locale(&self, request: &Request) -> Option<String> {
        // Look up the signed-in user's saved language here; a header stands in for it.
        request.header("x-user-language").map(str::to_owned)
    }
}

// In `Application::configure()`:
// .with_services(|app| {
//     app.singleton_as(async |_| Ok(Arc::new(UserLanguage) as Arc<dyn PreferredLocale>));
// })
```

`laravel_rust_lang::negotiate(header, &supported)` exposes the `Accept-Language` matching.

## Language files

```
lang/
  en.json              flat keys: {"Documentation": "Documentation"}  -> "Documentation"
  et.json              {"Documentation": "Dokumentatsioon"}
  en/messages.json     {"welcome": "Welcome, :name!"}                 -> "messages.welcome"
  en/routes.json       URL segment translations (see Localized routes)
  en/validation.json   validation wording and field labels (see Validation messages)
  et/...
  vendor/{namespace}/{locale}/{file}.json   overrides for a package's keys
```

- Nested objects flatten with dots: `{"greeting": {"morning": "Good morning"}}` in `messages.json` is `messages.greeting.morning`. Subfolders work the same way (`en/admin/users.json` is `admin.users.*`).
- An object whose keys are all plural categories (`zero`, `one`, `two`, `few`, `many`, `other`) is a plural entry: `{"one": ":count apple", "other": ":count apples"}`. The form is chosen with the locale's CLDR plural rules; a count with no matching form uses `other`.
- `:name` is a placeholder. `:Name` capitalizes the value's first letter, `:NAME` uppercases it.
- A key missing in the current locale comes from `LANG_FALLBACK_LOCALE`; a key missing there too translates to the key itself.
- A package registers its files under a namespace with `laravel_rust_lang::add_namespace("shop", lang_files!("lang"))` in its provider's `register`, and its keys are `shop::cart.empty`. The application overrides them key by key in `lang/vendor/shop/{locale}/cart.json`.

## Translating in Rust

```rust
use laravel_rust_lang::t;

let greeting = t!("messages.welcome", name = user.name);
let apples = t!("messages.apples", count = basket.len());
```

`t!` reads the source locale's files at compile time (from `[package.metadata.lang]`) and fails to compile when:

- the key doesn't exist in the source locale: `` translation key `messages.nope` does not exist in `en` ``;
- the entry is plural and has no `count`: `` `messages.apples` is a plural entry and needs `count` ``;
- a placeholder has no argument: `` `messages.welcome` needs `:name` ``;
- an argument matches no placeholder: `` `messages.welcome` has no `:nmae` placeholder for this argument ``.

Arguments are any `ToString` value; `count` is any integer and also fills `:count`. Namespaced keys (`"shop::cart.empty"`) are not checked. Editing a language file recompiles the code that uses it.

For keys only known at runtime:

```rust
let text = laravel_rust_lang::get("messages.welcome", &[("name", name)]);
let apples = laravel_rust_lang::choice("messages.apples", 3, &[]);
let known = laravel_rust_lang::has("messages.welcome"); // in the current locale, ignoring the fallback
```

The current locale is `laravel_rust_lang::locale()`. `set_locale("en")` changes it for the rest of the request, command or job, and `with_locale("en", future).await` runs one future in another locale, such as a notification in the recipient's language. Outside the application, including inside a bare `tokio::spawn`, `locale()` returns `"en"`; wrap spawned work in `with_locale`.

## Localized routes

Register routes inside `localized` to serve each of them in every locale at a translated URL:

```rust
use laravel::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;

use crate::http::handlers::{contact, products, welcome};

pub fn routes(route: &mut Router) {
    route.localized(|route| {
        route.get("/", welcome::show);
        route.get("/products", products::index);
        route.get("/products/{product}", products::show);
        route.get("/contact", contact::create);
        route.post("/contact", contact::store);
    });
}
```

Each literal URL segment is translated with `lang/{locale}/routes.json`, keyed by the segment as written in the route:

```json
{ "products": "tooted", "contact": "kontakt" }
```

A segment missing in a locale's `routes.json` uses the fallback locale's translation, else stays as written. `{parameters}` are never translated. With `et` as the default locale (unprefixed) and `LANG_LOCALES=et,en`, `/products/{product}` is served at:

| URL | Serves |
| --- | --- |
| `/tooted/{product}` | Estonian. Visiting it sets Estonian and remembers the choice. |
| `/en/products/{product}` | English, likewise. |
| `/products/{product}` | The canonical URL, as written in the route. `GET` and `HEAD` redirect (`302` with `X-Robots-Tag: noindex`) to the visitor's language, keeping the query string; other methods are served in it. |

When a locale's URL equals the canonical one (an untranslated route such as `/` in the unprefixed default locale), both share one route. A shared URL follows the session's language, else serves its locale, and visiting it doesn't count as a choice: framework links such as the login redirect point there whatever the visitor's language. Language switchers send a visitor choosing that locale through the switch endpoint so the choice is remembered.

With `LANG_DETECT_ON_ROOT=true`, a first-time visitor (no remembered language) whose browser prefers another supported language is redirected from `/` to that language's home page.

`.middleware(..)` on a localized route applies to every locale's copy:

```rust
use laravel::auth::Authenticate;

route.localized(|route| {
    route.get("/account", account::show).middleware(Authenticate);
});
```

## URLs: `route!` and `redirect!`

```rust
use laravel::prelude::*;
use laravel_rust_lang::{redirect, route};

route!(products::show, 5)?;                    // `/tooted/5` in `et`, `/en/products/5` in `en`
route!(products::show, 5, locale = "en")?;     // always `/en/products/5`
route!(products::show, product = 5, tab = "x")?;
redirect!(contact::create).with("status", "Sent!");
```

Import both macros from `laravel_rust_lang` explicitly in every file that uses them. `laravel::prelude::*` brings in the framework's `route!` and `redirect!` through a glob import, and an explicit `use` takes precedence over a glob. Without the import the code still compiles, but builds the canonical URL: every visitor then pays for an extra redirect, and a form posting there is handled in the negotiated locale instead of the page's. `lang:check` warns about files that use the macros without the import.

The macros take the framework's arguments plus an optional `locale = ..` in any position. A route parameter named `locale` is passed as `r#locale = value`. For a handler outside `localized`, they build the framework's URL. `route!` returns `laravel::Result<String>` and fails for a locale the route has no URL in; `redirect!` turns that failure into an error response, like the framework's `Redirect::route`.

## Frontend and language switchers

### Inertia

Share the `lang` prop from the application's Inertia middleware:

```rust
use laravel::inertia::{self, Props};
use laravel::prelude::*;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let mut props = Props::new();
        props.extend(laravel_rust_lang::inertia_props(request));
        Ok(props)
    }
}
```

The prop:

```json
{
    "lang": {
        "locale": "et",
        "fallback_locale": "en",
        "locales": ["et", "en"],
        "alternates": [
            { "locale": "et", "name": "Eesti", "url": "https://example.com/tooted/5", "active": true },
            { "locale": "en", "name": "English", "url": "https://example.com/en/products/5", "active": false }
        ],
        "messages": { "messages.welcome": "Tere, :name!", "messages.apples": { "one": ":count õun", "other": ":count õuna" } }
    }
}
```

`messages` is the current locale's strings over the fallback locale's, limited by `LANG_FRONTEND_FILES`. Use the npm package to read it: `useLang()` from `laravel-rust-lang/react`, `laravel-rust-lang/vue` or `laravel-rust-lang/svelte` gives `t`, `choice`, `has`, `locale` and `alternates`.

Set the document's language in the root view:

```html
<html lang="{{ locale() }}">
```

### The switcher list

`alternates` (also `laravel_rust_lang::alternates(&request)` in Rust and `alternates()` in templates) has one entry per locale in `LANG_LOCALES` order: `locale`, `name` (the language's own name, from `laravel_rust_lang::native_name`), `url` and `active`. On a localized route each `url` is the current page in that language, with the same parameters and query string. Elsewhere, and for a locale whose URL is the shared canonical one, it is `/locale/{locale}`.

`GET /locale/{locale}` remembers the locale in the session and redirects back to the page named by the `Referer` header, translated when it is a localized route. Only a same-origin `Referer` is followed; anything else, or no `Referer`, goes to `/`. An unsupported locale is a `404`. Don't put `rel="noreferrer"` on switcher links or use a `no-referrer` `Referrer-Policy`, or every switch lands on `/`.

Switcher links must be plain `<a href>` links, not Inertia's `<Link>` or `router.visit`, so that switching is a full page load:

- the root view renders again, which updates `<html lang>`, the `hreflang` links and the server-rendered `<head>`;
- every prop is rendered in the new language, not only those Inertia would reload;
- pages in the old language don't linger in Inertia's history and prefetch caches;
- a `/locale/{locale}` link writes the session, so if Inertia prefetching were enabled for it, merely hovering would switch the language.

Complete, accessible switchers (inline links and a dropdown) for each frontend are in `skills/laravel-rust-lang/references/`: `react.md`, `vue.md`, `svelte.md` and `minijinja.md`.

### hreflang

On a localized route, the `hreflang` middleware adds `<link rel="alternate" hreflang="..">` for every locale, `x-default` for the default locale's URL, and `og:locale` to the page's head. A route with a field placeholder such as `{product:id}` gets them only through `Localized` or `publish_alternates(&request)` (see [Slugs](#slugs)). A MiniJinja layout renders them with `{{ head() }}`, an Inertia root view with `{{ inertia_head }}`.

### MiniJinja

| Function | Returns |
| --- | --- |
| `t('messages.welcome', name='Mari')` | The translation; an integer `count=` picks the plural form. |
| `locale()` | The current locale. |
| `locales()` | `LANG_LOCALES`. |
| `alternates()` | The switcher list. |
| `route('products::show', 5)` | A localized route's URL in the current locale, or `locale='en'`. Other routes get the framework's URL. |

`route()` names a handler by its full path or by an end of it after a `::`. An ambiguous name fails to render and names the candidates. If the framework's own `route` function isn't registered, the localized one is called `lroute` instead.

## Validation messages

Validation errors are translated in the current locale, in both shapes the framework renders them: the JSON `422` response (`message` and `errors`) and the redirect back with errors and old input (Inertia forms included). The redirect is the framework's own, so the old input leaves out password fields as it always does; only the flashed errors are translated. The package ships the messages in English (the framework's own wording) and Estonian.

### `validation.json`

Each locale's `lang/{locale}/validation.json`:

```json
{
    "required": "Väli :attribute on kohustuslik.",
    "max_length": "Väli :attribute ei tohi olla pikem kui :max tähemärki.",
    "attributes": {
        "email": "e-posti aadress",
        "items.*": "toode nr :position",
        "rooms.*.name": "toa nimi nr :position"
    },
    "custom": {
        "email_taken": "Välja :attribute aadress on juba kasutusel."
    },
    "summary": {
        "one": ":message (ja veel üks viga)",
        "other": ":message (ja veel :count viga)"
    }
}
```

- **Rule keys** are the framework's rule names (`required`, `email`, `min_length`, `between`, `after`, ...) plus `invalid` for the generic "The :attribute field is invalid.". The package's `lang/en/validation.json` lists every one. Templates use the framework's placeholders: `:attribute`, `:Attribute`, `:min`, `:max`, `:value`, `:values`, `:other`, `:date`, `:format`, `:digits`, `:decimal`, `:index`, `:position`.
- **`attributes`** are field labels, filling `:attribute` (and `:other` / `:date` when those name another field). Keys are field paths: `email`, `address.city`. A `*` matches one path segment, so `items.*` labels `items.3` and `rooms.*.name` labels `rooms.0.name`; the most specific pattern wins. Labels may use `:index` (from 0) and `:position` (from 1) of the list item. A field without a label keeps the framework's English label inside the translated sentence. Field names inside lists aren't labelled either: `:values` of `required_with`, `required_with_all`, `required_without`, `required_without_all`, `present_with` and similar rules, and a `:other` that lists several fields (as `prohibits` does), keep the framework's English names.
- **`custom`** holds messages for `.message(..)` on a rule. When a custom message is a translation key that exists, it is translated, with `:attribute`, `:index` and `:position` filled:

  ```rust
  #[validate(email.message("validation.custom.email_taken"))]
  pub email: String,
  ```

  A custom message that isn't an existing key is left as written. Define the key in every locale, the source locale included.
- **`summary`** words the JSON `message` when there are several errors: the first error, then `:message (and :count more errors)`. It is a plural entry, so `:count` picks the right form.

Each key is looked up in the application's `lang/{locale}/validation.json` first, then in the package's own file for that locale (which `lang/vendor/laravel_rust_lang/{locale}/validation.json` can override key by key). There is no fallback to another locale: a rule the locale doesn't word keeps the framework's English message.

A new locale therefore shows English validation messages until its `lang/{locale}/validation.json` has every rule template. Start from the package's English: `laravel lang:publish` writes it to `lang/en/validation.json` (and the Estonian to `lang/et/validation.json`); `laravel lang:add de` then copies the English files to `lang/de/` for translation (or copy `lang/en/validation.json` to `lang/de/validation.json` yourself if the locale already exists).

### Behavior worth knowing

- When the current locale words every message exactly as the framework does (the package's English with no `validation.*` keys in the application), the renderer steps aside and the framework's response is returned byte for byte. A `lang/en/validation.json` in the application, including the one `lang:publish` writes, adds `validation.*` keys, so English then goes through the renderer: the same wording, but no longer the framework's own response byte for byte. Delete `lang/en/validation.json` if byte-identity matters, for example to snapshot tests.
- API routes (no session) follow the domain's locale in domain mode and pick the language from `Accept-Language` in path mode, so a client sending `Accept-Language: et` gets Estonian JSON errors.
- The package recognizes the framework's English messages to translate them. Messages longer than 4 KB aren't examined and are left as they are.
- A renderer the application registers for `InvalidInput` itself takes precedence over the package's.

## Translatable fields

`Translations` stores one text per language, such as a post title in every locale, in a single `json`/`jsonb` column. It serializes as a plain `{locale: text}` object, so the Inertia prop and the database column look the same.

```json
{ "et": "Tere", "en": "Hello" }
```

An empty string counts as missing, so a half-translated record shows another language's text instead of nothing. A blank form field arrives as `null` and is left out.

**Feature flags.** `Translations` is a plain serde type by default: it displays and works in props and templates. Using it as a model column or a validated input field needs this crate's `database` feature, which derives the framework's `db::Json`. `database` doesn't pick a database driver. Enable one of `database-sqlite`, `database-postgres` or `database-mysql` (each includes `database`), or enable the driver on `laravel-rust` yourself and let cargo unify the features. `compat/check.sh` in this repository compiles the combinations an application can use.

```toml
laravel-rust-lang = { version = "0.2", features = ["database-postgres"] }
```

Add a `json` (or `jsonb`) column in a migration; the field is `Translations`, or `Option<Translations>` for a nullable column.

### Reading

| Method | Returns |
| --- | --- |
| `get()` | text in the current locale, with the fallback below |
| `get_in("et")` | `Option<&str>`: exactly that locale; an empty string is `None` |
| `get_or_fallback_in("et")` | `&str`: that locale, with the fallback below |
| `has("et")` | whether that locale has non-empty text |
| `locales()` / `iter()` | the locales (and texts) that have an entry, in key order |
| `set(locale, text)` / `with(..)` / `remove(locale)` | change one language |

The fallback order is the requested locale, then `LANG_FALLBACK_LOCALE`, then the first non-empty text in `LANG_LOCALES` order, then any non-empty text, then `""`. A record with only `et` filled therefore shows the Estonian text in English too.

### Storing, validating and querying

```rust
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::validation::{Rules, Valid, ValidatesRequest};
use laravel_rust_lang::rules::{self, LocaleRule};
use laravel_rust_lang::{TranslatedColumn, Translations};

#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub body: Option<Translations>,
}

#[laravel::input]
pub struct StorePost {
    #[validate(required, rules::known_locales())]
    title: Translations,
}

// Reports each language's error under its own key, such as `title.en`, so a form can mark the
// right input. For one error under `title` instead, drop `per_locale` and put
// `rules::required_default_locale().max_length(255)` in the field's `#[validate(..)]`.
impl ValidatesRequest for StorePost {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules::per_locale(rules, "title", LocaleRule::new().required_default().max_length(255)))
    }
}

pub async fn store(Valid(input): Valid<StorePost>) -> laravel::Result<Post> {
    create!(Post { title: input.title }).await
}

pub async fn search(term: &str) -> laravel::Result<Vec<Post>> {
    let locale = laravel_rust_lang::locale();
    Post::query().filter(Post::title.locale(&locale).contains(term)).get().await
}
```

- **Field rules** go in `#[validate(..)]` and report one error under the field naming the languages that failed: `required_default_locale()`, `required_locales()`, `known_locales()` (rejects languages not in `LANG_LOCALES`) and `max_length(n)`. Combine them: `rules::required_locales().max_length(255)`. Like other custom rules they skip a missing field, so pair them with `required`. With only field rules, a missing default language gives one error under `title`.
- **`per_locale`** adds the rules from `ValidatesRequest::rules`, with one error per language under `title.en`, `title.et`, so a form can mark the right input. `LocaleRule` has `required()`, `required_default()` and `max_length(n)`. Use `per_locale` instead of the field's `required_default_locale()` / `max_length(..)`, not with them, or each problem is reported twice (under `title` and `title.et`); keep `required` and `known_locales()` on the field.
- Messages come from `translations.json`, with language names under `languages.{code}` in `lang/{locale}/`; `lang:publish` copies it with the other files, so add the names of your languages there. English and Estonian ship with the package.
- Posting `title[et]=Tere` only passes `required_default_locale` when `et` is the default. `required_locales()` fails it with one error under `title` naming the missing languages; `per_locale(.., LocaleRule::new().required())` reports it under `title.en` instead.
- **`Post::title.locale("et")`** (import `laravel_rust_lang::TranslatedColumn`) returns a JSON-path expression for that language's text, so `.eq(..)`, `.contains(..)` and the other comparisons work in `.filter(..)` and `order_by`. The locale must consist of `A-Za-z0-9_-`, which the framework's JSON path requires.

### Updating

`update!` replaces the whole JSON value, so an edit that sends one language would delete the others. Merge the changes into the stored value first:

```rust
use std::collections::BTreeMap;

use laravel::model::update;
use laravel::validation::Valid;
use laravel_rust_lang::{Translations, rules};

#[laravel::input]
#[validate(anyone)]
pub struct PostChanges {
    #[validate(required, rules::required_default_locale().max_length(255), rules::known_locales())]
    title: BTreeMap<String, Option<String>>,
}

pub async fn update(mut post: Post, Valid(changes): Valid<PostChanges>) -> laravel::Result<()> {
    let title = merged(post.title.clone(), changes.title);
    update!(post { title }).await?;
    Ok(())
}

// A blank input arrives as `None` and clears that language; a language left out keeps its text.
// The rules above reject a blank or missing default language, so an edit can't clear it.
fn merged(mut translations: Translations, changes: BTreeMap<String, Option<String>>) -> Translations {
    for (locale, text) in changes {
        match text {
            Some(text) => {
                translations.set(locale, text);
            }
            None => translations.remove(&locale),
        }
    }
    translations
}
```

### Showing it

- Rust: `post.title.get()`, or `format!("{}", post.title)`.
- MiniJinja: `{{ post.title|translated }}`, with the same fallback.
- Inertia and JavaScript: the prop is the full object; use `translated(value, lang)` or `useLang().translated(value)` from the `laravel-rust-lang` npm package.

## Slugs

`#[sluggable]` fills a per-language slug column from a `Translations` column, and `Localized<M>` finds the record by the slug in the URL's language. `/blogi/talv-tallinnas` and `/en/blog/winter-in-tallinn` are the same post. Needs the crate's `database` feature, and a `Translations` column for the slugs next to the source column (add it in a migration, a `json`/`jsonb` column that defaults to `{}`).

```rust
use laravel::model::model;
use laravel_rust_lang::slug::Localized;
use laravel_rust_lang::{Translations, sluggable};

#[sluggable(from = title, fallback = "post", reserved = ["create", "uus"])]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

// GET /blog/{post:slug}, registered inside `route.localized(..)`.
pub async fn show(post: Localized<Post>) -> String {
    post.title.get().to_owned()
}
```

Put `#[sluggable(..)]` above `#[model]`: it adds `hooks` to the model, implements `Hooks` and the `Sluggable` trait, and generates the slugs when a record is created or updated.

| Option | Default | Meaning |
| --- | --- | --- |
| `from = title` | required | The `Translations` column the slugs are made from. |
| `to = slug` | `slug` | The `Translations` column that holds the slugs. |
| `on_update = keep \| regenerate` | `keep` | What an update does to a slug whose source text changed. |
| `param = "post"` | the model's route parameter | The route parameter that holds the slug, as in `/blog/{post:slug}`. |
| `fallback = "post"` | none | The text whose slug a language gets when its title has no letters or digits (`"!!!"`). Give it a letter or digit; the macro doesn't check, and one without leaves those languages with no slug. |
| `reserved = ["create", "uus"]` | none | Words generated slugs never equal, such as the names of sibling routes; a title of `Create` gets `create-2`. |

A misuse (an unknown option, a missing column, `#[sluggable]` below `#[model]`, or one on a model that already has `#[model(hooks)]`) is a compile error that says what to change.

### How slugs are made

- `laravel_rust_lang::slug::slugify(text)` transliterates to ASCII with the `deunicode` crate and then applies the framework's `Str::slug`: `Talv Tallinnas` becomes `talv-tallinnas`, `Õun ja Äädikas` becomes `oun-ja-aadikas`, `Привет мир` becomes `privet-mir`. It needs no `database` feature.
- On create, every language with source text and no slug gets one. On update, a language that gained source text and has no slug gets one. With `on_update = regenerate`, a language whose source text changed also gets a new slug, unless the same update sets that slug to a different value. An update that sets a slug to the value it already has doesn't count as setting it, so that slug is regenerated.
- A slug is unique within its language in the table: the first duplicate gets `-2`, then `-3`. The record's own slug doesn't count on update. Two posts titled `Tere` in Estonian get `tere` and `tere-2`.
- A slug that is set explicitly (in `create!`, or in an update) is never overwritten. Explicit slugs are stored as given: they aren't slugified or checked for uniqueness.
- A language with no source text gets no slug, and never the fallback: `fallback` is for text that slugifies to nothing, not for a missing translation.
- Changing a title never changes the slug with the default `keep`, so published links keep working. There is no slug history: with `regenerate`, the old URL answers `404`.

`slugify` is lossy by design. `C++` becomes `c`, `50%` becomes `50`, an emoji becomes its name (`grinning`), and transliteration doesn't depend on the language (`Ä` is always `a`, never `ae`), and Chinese, Japanese and Korean text is romanized. Two titles can therefore make the same base slug; the `-2` suffix keeps them apart. Set the slug explicitly when you want something else.

### A model with its own hooks

A model that already has `#[model(hooks)]` can't use `#[sluggable]`. Implement `Sluggable` by hand and call the helpers from your hooks:

```rust
use laravel::model::{Changes, Column, Draft, Hooks, model};
use laravel_rust_lang::Translations;
use laravel_rust_lang::slug::{Sluggable, generate_on_create, generate_on_update};

#[model(hooks)]
pub struct Article {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

impl Sluggable for Article {
    fn source() -> Column<Self, Translations> {
        Article::title
    }

    fn slug() -> Column<Self, Translations> {
        Article::slug
    }

    fn slugs(&self) -> &Translations {
        &self.slug
    }

    fn slugs_mut(&mut self) -> &mut Translations {
        &mut self.slug
    }
}

impl Hooks for Article {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        generate_on_create(draft).await?;
        // ... the model's own work
        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        generate_on_update(self, changes).await?;
        // ... the model's own work
        Ok(())
    }
}
```

`laravel_rust_lang::slug::unique_slug::<M>(base, locale, except_key)` is the uniqueness step on its own. `Sluggable` also has the associated constants `ON_UPDATE`, `SLUG_PARAMETER`, `SLUG_FALLBACK` and `RESERVED_SLUGS` that the attribute's options set; override them in the impl.

### Finding records: `Localized<M>`

`Localized<Post>` is a handler argument that dereferences to the `Post` (`into_inner()` takes it). Register the route inside `route.localized(..)` with the slug as a field placeholder, `/blog/{post:slug}`; the route's three URLs are then `/blog/..`, `/blogi/..` and `/en/blog/..` as usual.

- It finds the record whose slug in the URL's language is the URL's slug. An unknown slug is a `404`.
- A slug that belongs to another language of a record, such as `/en/blog/talv-tallinnas`, answers `301` to the record's URL in the URL's language, `/en/blog/winter-in-tallinn`, keeping the query string. The `301` is permanent, so browsers and CDNs cache it. Only `GET` and `HEAD` are redirected; `POST`, `PUT` and the like are served.
- A record with no slug in the URL's language is served under the slug of another language, without a redirect.
- On a pure canonical URL, a `GET` is redirected to the visitor's language before the extractor runs, and then to the right slug if that differs: two redirects in a row. Other methods reach the extractor, which looks the slug up in the visitor's language first, then in the others. A canonical route shared with one language (see Localized routes) is looked up the same way.
- Use at most one `Localized` per route. With two, a `hreflang` link can keep another record's slug.
- Duplicate slugs, which only explicit slugs can make, resolve to the lowest key.

### Links, switcher and hreflang

`Translations` is a route parameter. `route!(show, &post)` fills `{post:slug}` with the slug in the URL's language (`/blogi/talv-tallinnas`; `locale = "en"` gives `/en/blog/winter-in-tallinn`), and so do `redirect!` and the MiniJinja `route()`. It never falls back to another language's slug, since an English URL must not carry an Estonian slug: a record with no slug in the target language makes `route!` return an error that names the language.

- **Switcher.** After `Localized` found the record, `alternates` (and the template `alternates()` and the Inertia `lang` prop) use each language's own slug, so switching on `/blogi/talv-tallinnas` lands on `/en/blog/winter-in-tallinn`. A language the record has no slug in goes through `/locale/{locale}` instead, which changes the language and redirects to the page's URL in it, such as `/en/blog/<et-slug>`, served directly without a second redirect. The double redirect is for a switcher entry that goes through the endpoint because its URL is shared with the canonical one while the record does have a slug in that language: the endpoint leads to the canonical URL, which then redirects to the slug.
- **hreflang.** Each language with a slug gets its own `hreflang` link and `og:locale`. A language without a slug has none, and `x-default` is left out when the default language has no slug. The `hreflang` middleware leaves routes with a field placeholder to `Localized`.
- **A route with a field placeholder that doesn't use `Localized`**, such as `/blog/by-id/{post:id}`, has no `hreflang` links unless the handler calls `laravel_rust_lang::publish_alternates(&request)`.
- The Inertia `lang` prop is lazy: it is built when the page is rendered, after `Localized` found the record.

When you build a link yourself, pick a language the record has a slug in. This is the playground's helper, and it keeps a list from failing on a record without usable slugs:

```rust
use laravel_rust_lang::{LangConfig, route};

// The language a post's links use: the current one when the post has a slug in it, else the
// default language, else any language it has a slug in. `None` for a post without slugs.
fn link_locale(post: &Post) -> Option<String> {
    let current = laravel_rust_lang::locale();
    let default = laravel::config().section::<LangConfig>().default_locale.clone();
    [current, default]
        .into_iter()
        .find(|locale| post.slug.has(locale))
        .or_else(|| post.slug.iter().next().map(|(locale, _)| locale.to_owned()))
}

fn post_url(post: &Post) -> laravel::Result<Option<String>> {
    link_locale(post)
        .map(|locale| route!(show, post, locale = locale))
        .transpose()
}
```

### Index the slugs

Two requests that create the same title at once can both pass the uniqueness check, since the check and the insert are separate queries. Add a unique expression index per language in the migration; a language added to `LANG_LOCALES` later needs its own index.

```sql
-- PostgreSQL (jsonb)
CREATE UNIQUE INDEX posts_slug_et_unique ON posts ((slug->>'et'));
-- MySQL 8 (json): a functional index
CREATE UNIQUE INDEX posts_slug_et_unique ON posts ((CAST(slug->>'$.et' AS CHAR(191))));
-- SQLite
CREATE UNIQUE INDEX posts_slug_et_unique ON posts (json_extract(slug, '$.et'));
```

A missing language is `NULL`, which unique indexes allow many times. The playground's migration backfills slugs for existing rows with `slugify` before creating the indexes.

## Domains per language

Serve each language from its own domain (`example.ee` in Estonian, `example.com` in English) instead of `/en` prefixes. Map every locale to a host:

```dotenv
LANG_DEFAULT_LOCALE=et
LANG_LOCALES=et,en
LANG_DOMAINS=et=example.ee,en=example.com
```

Nothing changes in the routes: the same `route.localized(..)` block serves `/tooted/5` on `example.ee` and `/products/5` on `example.com`. Segments are still translated with `routes.json`, but no URL has a `/{locale}` prefix. Leave `LANG_DOMAINS` empty (or unset) to keep path prefixes; an empty value or a trailing comma adds no entry.

The application fails to boot when an entry isn't `locale=host`, names a locale that isn't in `LANG_LOCALES`, repeats a locale or a host, gives a host that is not a bare host or `host:port` (no scheme, path or `@`), leaves a locale in `LANG_LOCALES` without a host, or lists two hosts that differ only by their port (`example.com:8000` and `example.com:9000`): the router tells domains apart by host alone. Hosts are compared case-insensitively, and a port is only needed for a non-standard one such as `example.test:8080`; `:80` and `:443` are dropped. IPv6 literals and non-ASCII hosts are not supported; write an internationalized domain in punycode (`xn--..`).

### Behavior

- The domain's locale is authoritative. On `example.ee` every request is Estonian, whatever the session, a `PreferredLocale` hook or `Accept-Language` say, and visiting it never writes the session. Those three only apply on a host that is not one of the locale domains.
- `LANG_PREFIX_DEFAULT_LOCALE` and `LANG_DETECT_ON_ROOT` are ignored: the default locale has no prefix to add, and `/` on a domain is that domain's home page.
- An untranslated route such as `/` or `/contact` exists on both domains and each serves it in its own language.
- A host that isn't a locale domain (the `APP_URL` host when it isn't one, an IP address, a preview URL) doesn't match the locale routes. A `GET` or `HEAD` to a canonical URL there redirects (`302`, `X-Robots-Tag: noindex`, query kept) to the same page on the negotiated locale's domain; other methods are served in the negotiated locale.
- A `Host` header with another case or the default port (`Example.EE`, `example.ee:443`) still reaches the right locale.

### Links across domains

`route!`, `redirect!` and the template `route()` build absolute URLs on the locale's domain: `route!(products::show, 5, locale = "en")` on `example.ee` is `https://example.com/products/5`, and without `locale = ..` the current locale's URL is `https://example.ee/tooted/5`. The scheme is the current request's. The port is the one configured for the target host in `LANG_DOMAINS`, if any; the request's own port is never carried to another domain. Outside a request, URLs use `APP_URL`'s scheme.

The switcher list (`alternates`), `hreflang` and the Inertia `lang` prop use the same absolute URLs, so `hreflang` points search engines at the other domain's page, with slugs per language as in [Slugs](#slugs). A slug from another language redirects (`301`) to the right slug on the same domain.

`GET /locale/{locale}` redirects to the target locale's domain, to the page named by the `Referer`, translated when it is a localized route and with its query string kept: `https://example.ee/tooted?page=2` becomes `https://example.com/products?page=2`. The `Referer` is followed when its origin is the current request's, or when it is a locale domain on the same scheme (any port, no `user@`). Anything else goes to the target domain's `/`. The choice is written to the session of the host that handled the request.

### Sessions and caches

Cookies belong to one host, so each domain has its own session, login and CSRF token: a visitor signed in on `example.ee` is not signed in on `example.com`. Share a session across domains only deliberately (single sign-on, a cross-domain token); the package does nothing for it. As in path mode, a cache or CDN in front of the application must vary on the `Host` header (most do by default).

### Trusted hosts in production

In `local` and `testing` the framework doesn't check hosts. In production it answers only the host in `APP_URL` and its subdomains and rejects other hosts with `400`. `trust_hosts` **replaces** that default, so list `APP_URL`'s host and every locale domain:

```rust
use laravel::foundation::ApplicationBuilder;

pub fn trust_locale_domains(application: ApplicationBuilder) -> ApplicationBuilder {
    application.with_middleware(|middleware, _| {
        // The list replaces the default (APP_URL's host), so it names that host too.
        middleware.trust_hosts(["example.com", "example.ee"]);
    })
}
```

If you also run behind a proxy that terminates TLS, trust it with `trust_proxies` so the request's scheme is `https` and generated cross-domain URLs are too.

### Local setup with Herd

Link a second site name to the same application and map both hosts in `.env`:

```sh
herd link myapp-en && herd secure myapp-en
```

```dotenv
LANG_DOMAINS=et=myapp.test,en=myapp-en.test
```

`https://myapp.test` is then Estonian and `https://myapp-en.test` English.

## Dates and numbers

The `fmt` feature (on by default) formats dates, times, relative times, numbers, percentages, file sizes and money for the current locale, from CLDR data compiled into the binary by [ICU4X](https://github.com/unicode-org/icu4x). It has Rust functions in `laravel_rust_lang::fmt`, MiniJinja filters, and matching functions in the npm package.

```toml
# Cargo.toml: leave `fmt` out to drop the ICU data
laravel-rust-lang = { git = "https://github.com/veltix/laravel-rust-lang", default-features = false, features = ["inertia", "minijinja"] }
```

### In Rust

Every function formats for the request's locale and has an `_in` variant taking the locale first (`fmt::date_in("et", ..)`).

```rust
use laravel::time::{Timestamp, ZonedDateTime, civil};
use laravel_rust_lang::fmt::{self, Style};

// The `_in` variants take the locale first; without it, the current locale is used.
fn formats_in_a_locale() {
    let posted: ZonedDateTime = "2026-12-06T14:05:09[Europe/Tallinn]".parse().unwrap();

    assert_eq!(fmt::date_in("en", &posted, Style::Long), "December 6, 2026");
    assert_eq!(fmt::date_in("et", &posted, Style::Medium), "6. dets 2026");
    assert_eq!(fmt::time_in("et", &posted, Style::Short), "14:05");
    assert_eq!(fmt::datetime_in("et", &posted, Style::Short), "06.12.26, 14:05");
    assert_eq!(fmt::date_in("en", civil::date(2026, 12, 6), Style::Short), "12/6/26");

    assert_eq!(fmt::number_in("en", 1234.5), "1,234.5");
    assert_eq!(fmt::number_in("et", 1234.5), "1234,5");
    assert_eq!(fmt::number_with_in("en", 1.23456, 2), "1.23");
    assert_eq!(fmt::percent_in("en", 0.256), "26%");
    assert_eq!(fmt::file_size_in("en", 1_258_291), "1.2\u{a0}MB");
    assert_eq!(fmt::currency_in("en", 1234.5, "EUR"), "€1,234.50");
    assert_eq!(fmt::currency_in("et", 1234.5, "EUR"), "1234,50\u{a0}€");
    assert_eq!(fmt::currency_in("en", 1234.5, "jpy"), "¥1,235");
}

// In a handler, the locale is the request's and `LANG_TIMEZONE` places timestamps.
fn formats_in_the_current_locale(created_at: Timestamp, total: f64) -> (String, String, String) {
    (
        fmt::datetime(created_at, Style::Medium),
        fmt::for_humans(created_at),
        fmt::currency(total, "EUR"),
    )
}
```

| Function | Result |
| --- | --- |
| `date(value, style)`, `time(value, style)`, `datetime(value, style)` | `Style::Short`, `Medium`, `Long` or `Full`: CLDR's lengths. Times show seconds in every style but `Short`; no style shows the time zone. |
| `for_humans(value)` | `"3 days ago"`, `"in 2 hours"`, relative to `laravel::now()` (so a moved test clock works). |
| `number(n)`, `number_with(n, digits)` | At most 3 fraction digits, or exactly `digits`, rounding halves away from zero. |
| `percent(ratio)` | `0.256` is `26%`: whole percentages. |
| `file_size(bytes)` | 1024-based `B`, `KB`, `MB`, `GB`, `TB`, with one fraction digit below 10 and a no-break space: `1.2 MB`, `1,2 MB`. |
| `currency(amount, "EUR")` | The currency's symbol where the locale puts it, and the currency's own fraction digits. |

What to expect:

- **Values.** Dates take a `Timestamp`, a `ZonedDateTime`, a `civil::DateTime` or a `civil::Date` (or a reference to one). Numbers take any integer or float.
- **Time zones.** `LANG_TIMEZONE` (an IANA name such as `Europe/Tallinn`, default `UTC`) is the zone dates are shown in; an unknown name stops the application from booting. A `Timestamp` shows in it, so `2026-12-06T22:30:00Z` is `7. detsember 2026` on Tallinn's clock. A `ZonedDateTime` keeps its own zone, except one in UTC, which shows in `LANG_TIMEZONE` like a `Timestamp`: `laravel::now()` is UTC-zoned, and you almost never want its UTC wall clock. (Set `LANG_TIMEZONE=UTC` to keep UTC.) A `civil::DateTime` or `civil::Date` shows as written. A date has no time of day, so `time` gives an empty string and `datetime` the date alone. Civil values passed to `for_humans` are read in `LANG_TIMEZONE`. Outside an application the zone is UTC.
- **Relative times.** Always numeric (`"1 day ago"`, never "yesterday"), in whole units, floored: under 60 s in seconds, under 60 min in minutes, under 24 h in hours, under 30 days in days, under 12 30-day months in months, else 365-day years (at least 1). "Now" counts as past: `0 seconds ago`.
- **Odd numbers.** Nothing panics. `NaN` and the infinities format with the locale's sign (`NaN`, `∞`, `-∞` in `en`, `−∞` in `et`), and negative zero, also after rounding (`-0.001` with 2 digits is `0.00`), has no sign. A large integer keeps every digit.
- **Estonian grouping.** CLDR's minimum grouping digits for `et` is 2, so `1234.5` is `1234,5` and `12345.5` is `12 345,5` (with a no-break space).
- **Currency.** The code is ISO 4217, in either case (`"eur"` is `"EUR"`), and the currency's minor units apply: `JPY` has none (`¥1,235`), `BHD` has three (`BHD 1.000`). A well-formed code CLDR has no data for (`"XYZ"`) shows as itself in the symbol's place (`XYZ 1,234.50`). Any other code (`"euro"`, `""`) follows the number, after a no-break space: `1,234.50 euro`. An amount that rounds to zero has no sign (`€0.00`, not `-€0.00`); negative amounts use the locale's pattern (`-€1,234.50`).
- **Unknown locales.** A locale ICU has no data for, or that isn't a language tag, formats with `LANG_FALLBACK_LOCALE`, else ICU's root locale. Only the language, script and region count: `-u-nu-thai` and other extensions are ignored, so other numbering systems aren't supported.
- **Calendars.** Gregorian in every locale.
- **Caches.** ICU formatters are built once per thread and language; the memo of requested tags holds at most 64 entries and each formatter cache at most 256, and each starts over beyond that, so tags taken from requests can't grow them without bound.

### In MiniJinja templates

With the `minijinja` feature, the provider registers the filters below in the current locale and zone. Dates come as Jiff serializes them: a timestamp (`2026-12-06T22:30:00Z`), a zoned value (`2026-12-06T14:05:09+02:00[Europe/Tallinn]`, in its own zone), a civil date and time or a civil date; an integer or float is Unix seconds. Numbers come as numbers or numeric text.

```html
<time datetime="{{ post.created_at }}">{{ post.created_at|date_local("long") }}</time>
{{ post.created_at|datetime_local }} · {{ post.created_at|for_humans_local }}
{{ views|number }} views · {{ order.total|currency("EUR") }} · {{ upload.size|file_size }} · {{ share|percent }}
```

| Filter | Arguments |
| --- | --- |
| `date_local`, `datetime_local` | `style`: `"short"`, `"medium"` (default), `"long"`, `"full"`, positional or `style=`. |
| `time_local` | `style`, `"short"` by default. |
| `for_humans_local` | none. |
| `number` | `digits` (none: at most 3 fraction digits). |
| `percent`, `file_size` | none. |
| `currency` | the ISO 4217 code. |

The filters never fail on data: a missing or `none` value renders as nothing and a value that isn't a date or number (`"not a date"`) as itself, so one bad record doesn't break a page. An unknown `style` is a template error.

### In Inertia pages

The `lang` prop carries `timezone` (`LANG_TIMEZONE`), and the npm package's formatters use it:

```ts
import { useLang } from 'laravel-rust-lang/react';

const { formatDate, formatCurrency } = useLang();
formatDate(post.created_at, 'long'); // "7. detsember 2026"
```

See the [npm package's README](https://github.com/veltix/laravel-rust-lang/tree/main/js#formatting) for the functions. They are the same list, with the same rules, on `Intl`.

### Rust and browser output

Rust output comes from ICU4X's compiled CLDR data and the browser's from its own CLDR, so a string rendered on the server can differ slightly from one rendered in the browser. The package's parity tests run 169 shared cases through both and pin the differences. Two are known, and normalized in the tests only:

- **`en` AM/PM.** CLDR 42+ puts a narrow no-break space (U+202F) before `AM`/`PM` (`2:05 PM`), where current Chrome and Node emit a plain space (U+0020).
- **`et` long dates.** CLDR's long pattern is `d. MMMM y` and browsers write `6. detsember 2026`; ICU4X 2.4 derives the long year-month-day field set from skeleton data and writes `6 detsember 2026`, without the dot. No stable ICU4X option changes it.

When a page must match exactly, render the string once on the server and send it as a prop (or in HTML) instead of formatting it again in the browser; that also avoids hydration mismatches, which relative times ("in 2 hours") invite since the server's and the browser's clocks differ.

### Binary size, dependencies and opting out

On the playground application's release build, `fmt` adds 987,504 bytes (0.94 MiB; 53.11 MB without, 54.10 MB with). Applications that don't format anything can leave it out with `default-features = false` (and add back `database`, `inertia` and `minijinja` as needed): the `fmt` module, the filters and their ICU data are then not compiled.

Relative times use `icu_experimental`, which isn't stable, so it is pinned to `=0.7.0` (with the matching ICU 2.4 crates). An application that depends on another `icu_*` version, or on `icu_experimental` itself, may fail to resolve; leave `fmt` out or align the versions. `icu_experimental` also pulls in casemap, list, normalizer and properties data that can't be turned off.

## Authorization messages

A `403` whose body contains the framework's "This action is unauthorized." (JSON, an error page or an Inertia error page) gets the current locale's translation instead. It is looked up, first match wins, in:

1. the application's `lang/{locale}/auth.json` key `unauthorized` (what `lang:publish` writes);
2. `lang/vendor/laravel_rust_lang/{locale}/auth.json`, the override of the package's key;
3. the package's own `auth.json` (`en` and `et`).

```json
{ "unauthorized": "Teil pole selleks toiminguks õigust." }
```

A text equal to the English original leaves the response untouched. A translation containing `<`, `>`, `&`, `"` or `\` is ignored, so the text is safe in both JSON and HTML.

## Commands

### `lang:add {locale}`

```sh
laravel lang:add de
```

Copies the source locale's files (`lang/en.json`, `lang/en/**/*.json`, except `vendor/`) to the new locale, never overwriting an existing file. Then add the locale to `LANG_LOCALES` and translate the copies, including `routes.json` and `validation.json`.

### `lang:publish`

```sh
laravel lang:publish [--force]
```

Copies the package's language files (`validation.json`, `auth.json` and `translations.json` in `en` and `et`) into `lang/en/` and `lang/et/`, skipping existing files unless `--force`. The published files are read as the application's own: edit `lang/{locale}/auth.json` to change the 403 message, and `validation.json` to change validation wording. Publishing `lang/en/validation.json` means English validation errors are no longer the framework's response byte for byte (see [Validation messages](#behavior-worth-knowing)).

### `lang:check`

```sh
laravel lang:check [--unused] [--locales et,en]
```

Run it in CI. It exits with `1` when it finds errors:

- language files that aren't valid JSON, package overrides under `lang/vendor/` included;
- configured locales without language files, or a source locale without any;
- keys used in `src/` or `resources/` but missing from the source locale: `t('..')`, `choice('..')`, `$t('..')`, `$choice('..')` and method calls such as `lang.t('..')` or `$lang.choice('..')` in `.ts`, `.tsx`, `.js`, `.jsx`, `.vue` and `.svelte` files, and `t('..')` in `resources/views/**/*.html`;
- translations whose placeholders differ from the source locale's.

It warns, exiting with `0`, about keys missing in a locale, Rust files that use `route!` or `redirect!` without importing them from `laravel_rust_lang`, and overrides in `lang/vendor/{namespace}/` of a registered package's keys that the package doesn't have or whose placeholders differ from the package's entry (in the same locale, else the source locale). Run as `laravel lang:check`, the command sees the packages the application's providers register. `--unused` lists source keys nothing references (`validation`, `routes` and `auth` files count as used; a template-literal call such as `` t(`status.${name}`) `` counts every key under `status.`). In Rust, `t!("..")`, `laravel_rust_lang::get/choice/has("..")` and `lang::get/choice/has("..")` count as usage. A bare `get("..")` brought in with `use laravel_rust_lang::get` isn't detected (the name is too common to match safely), so its key is listed as unused; call it with a path instead. `--locales` replaces `LANG_LOCALES`, which is otherwise read from the environment or `.env`. CI runners usually have no `.env`, so pass `--locales et,en` (or set `LANG_LOCALES`) there; without either, the configured-locale checks are skipped.

All three commands take `--path <application root>` (default `.`).

## Limits and caveats

- **At most 16 locales.** Each locale's copy of a route is a distinct handler type numbered at compile time, and the numbers stop at 16. More fails at boot.
- **No `prefix` groups around `localized`.** Call `localized` on a route file's top-level router. A `prefix` group's segments wouldn't be translated or prefixed with the locale, so the application refuses to boot when a localized route is served at another URI than the one it registered.
- **One handler per localized route.** URLs are looked up by handler, so a handler used by two localized routes would be ambiguous; that fails at boot. Give each route its own handler function. (A `GET` and a `POST` on the same URI already have different handlers.)
- **`/locale/{locale}` is reserved** for the switch endpoint.
- **Domains per language** has no IPv6 or non-ASCII hosts (use punycode), no two hosts differing only by port, and no per-domain `prefix_default_locale` or `detect_on_root`.
- **Caches must vary on the session cookie.** Canonical URLs redirect by the visitor's remembered language (then `Accept-Language`), and shared URLs render in it. A page cache, CDN or reverse proxy keyed only on the URL would serve one visitor's language to the next. Vary on the session cookie and `Accept-Language`, or don't cache those URLs.
- **Framework internals.** The package relies on three `#[doc(hidden)]` items of `laravel-rust`: `Handler::into_method_router` (to register per-locale copies of a handler), `laravel::url::__private` (to build URLs from string parameters) and the `@params` arm of the framework's `route!` macro (so `route!` / `redirect!` accept the framework's argument syntax). They aren't covered by the framework's semver promises.

## Upgrading laravel-rust

Run the package's tests after every upgrade:

```sh
cargo test -p laravel-rust-lang
```

They exercise the hidden framework items above, and `tests/validation_templates.rs` pins the package's English validation templates to the framework's: it reads `messages.rs` from the resolved `laravel-rust-http` sources and fails, listing each added, removed or changed rule, when the framework's wording moved. Update `lang/en/validation.json` (and every other shipped locale) to match before releasing.

## License

MIT. See [LICENSE](LICENSE).
