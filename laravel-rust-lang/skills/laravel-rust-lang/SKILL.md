---
name: laravel-rust-lang
description: Translates a Laravel for Rust application (i18n, localization, multilingual sites) with the laravel-rust-lang crate - locale selection, language files, the compile-checked t! macro, translated (localized) routes, route!/redirect! URLs, language switchers for React, Vue, Svelte and MiniJinja, translated validation messages, and the lang:add, lang:publish and lang:check commands. Use when adding a language or locale, making a site multilingual, translating text or URLs, building a language switcher, translating validation errors, or checking language files in CI.
---

# Translations with laravel-rust-lang

`laravel-rust-lang` adds translations to a Laravel for Rust application: JSON language files under `lang/`, a `t!` macro checked at compile time, routes registered once per locale at translated URLs (`/products/5`, `/tooted/5`, `/en/products/5`), a language switcher, translated validation and authorization messages, and console commands. The `laravel-rust-lang` npm package translates the same files in React, Vue and Svelte pages.

Language switcher components, ready to copy:

- React: [references/react.md](references/react.md)
- Vue: [references/vue.md](references/vue.md)
- Svelte: [references/svelte.md](references/svelte.md)
- MiniJinja templates: [references/minijinja.md](references/minijinja.md)
- Translatable model fields (`Translations`): [references/translatable-fields.md](references/translatable-fields.md)
- Per-language slugs (`#[sluggable]`, `Localized<M>`): [references/slugs.md](references/slugs.md)
- Domains per language (`LANG_DOMAINS`): [references/domains.md](references/domains.md)
- Dates, numbers and money (`fmt`, `LANG_TIMEZONE`): [references/formatting.md](references/formatting.md)

## Install

`Cargo.toml` (the crate isn't on crates.io yet, so it comes from Git; once releases are published, use `version = "0.1"` instead):

```toml
[dependencies]
laravel-rust-lang = { git = "https://github.com/veltix/laravel-rust-lang", features = ["inertia", "minijinja"] }

# Where `t!` and the console commands find the source language files (these are the defaults).
[package.metadata.lang]
source_locale = "en"
lang_dir = "lang"
```

The `inertia` feature adds `inertia_props`; `minijinja` adds the template functions. Enable the ones the app uses.

Register the provider in `src/app.rs`. `lang_files!("lang")` embeds every `.json` file under `lang/` into the binary at compile time, so the language files don't need to be deployed:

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

- adds `resolve_locale` (picks the request's locale) and `hreflang` (adds `<link rel="alternate" hreflang>` and `og:locale` to localized pages; a route with a field placeholder such as `{product:id}` gets them only through `Localized` or `publish_alternates(&request)`, see the slugs reference) to the `web` middleware group, and `resolve_api_locale` (from `Accept-Language`) to the `api` group;
- registers `GET /locale/{locale}`, the language switch endpoint;
- translates the framework's validation errors (the JSON `422` and the errors flashed with the redirect back, whose old input stays the framework's, without password fields) and, on both the `web` and `api` groups, its "This action is unauthorized." `403` message;
- adds the MiniJinja functions `t`, `locale`, `locales`, `alternates` and a locale-aware `route`;
- adds the `lang:add`, `lang:publish` and `lang:check` commands;
- checks the configuration, the language files and the localized routes at boot, so mistakes stop the app from starting instead of failing on a request.

For a frontend, add the `laravel-rust-lang` npm package. It isn't on npm yet: clone https://github.com/veltix/laravel-rust-lang next to the app, run `npm ci && npm run build` in its `js/` directory, and add `"laravel-rust-lang": "file:../laravel-rust-lang/js"` to the app's `package.json` dependencies (the package's README, under Development, also shows how to alias its sources instead of building).

## Configuration

| Env | Default | Meaning |
| --- | --- | --- |
| `LANG_DEFAULT_LOCALE` | `en` | Locale used when nothing else picks one. Its URLs have no `/{locale}` prefix. |
| `LANG_LOCALES` | `en` | Every supported locale, comma separated. At most 16. Order is the switcher's order. |
| `LANG_FALLBACK_LOCALE` | `en` | Where a key missing in the current locale is looked up. |
| `LANG_PREFIX_DEFAULT_LOCALE` | `false` | `true` gives the default locale a prefix too (`/et/tooted`). |
| `LANG_DETECT_ON_ROOT` | `true` | A first visit to `/` with another browser language redirects to that language's home. |
| `LANG_FRONTEND_FILES` | (all) | Files sent to the frontend, comma separated: file names, `json` for the flat `{locale}.json`, `ns::file` for a package's file. Empty sends every app file. `routes` and `validation` are never sent. |

The defaults are English only. A multilingual app sets them, for example an Estonian site with English pages (the setup the examples below assume): `LANG_DEFAULT_LOCALE=et`, `LANG_LOCALES=et,en`, `LANG_FALLBACK_LOCALE=en`.

The app fails to boot when `LANG_LOCALES` is empty, lists more than 16 locales, repeats one, or doesn't include the default or fallback locale.

Locale for a web request, first match wins: the localized route's URL (`/en/...` is English), the locale remembered in the session, the optional `PreferredLocale` hook, `Accept-Language`, `LANG_DEFAULT_LOCALE`. API routes have no session and use `Accept-Language`, then the default.

The session is written only by an explicit choice: following a locale's URL or the switch endpoint. Negotiation never writes it, so when a user changes their browser language or saved preference, the next request picks it up instead of being stuck on an old guess.

To use a signed-in user's saved language, implement `PreferredLocale` (it needs the `async-trait` crate) and bind it. A locale it returns that isn't in `LANG_LOCALES` is ignored:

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

## Files

```
lang/
  en.json              flat keys: {"Documentation": "Documentation"} -> t('Documentation')
  et.json
  en/messages.json     nested keys: {"welcome": "Welcome, :name!"} -> messages.welcome
  en/routes.json       URL segment translations (see Localized routes)
  en/validation.json   validation wording and field labels (see the crate README)
  et/...
  vendor/{package}/{locale}/{file}.json   overrides for a package's keys, key by key
```

Nested objects flatten with dots (`{"greeting": {"morning": ".."}}` is `messages.greeting.morning`). An object whose keys are all plural categories (`zero`, `one`, `two`, `few`, `many`, `other`) is a plural entry: `{"one": ":count apple", "other": ":count apples"}`. Plural forms follow CLDR rules for the locale.

Placeholders are `:name`. `:Name` capitalizes the value's first letter and `:NAME` uppercases it. A missing key translates to the key itself. A package's keys are `namespace::file.key` (the package registers them with `laravel_rust_lang::add_namespace`).

## Translating in Rust

```rust
use laravel_rust_lang::t;

let greeting = t!("messages.welcome", name = user.name);
let apples = t!("messages.apples", count = basket.len());
```

`t!` reads the source locale's files (`[package.metadata.lang]`) at compile time. It fails to compile when:

- the key doesn't exist in the source locale: `` translation key `messages.nope` does not exist in `en` ``;
- the entry is plural and has no `count`: `` `messages.apples` is a plural entry and needs `count` ``;
- a placeholder has no argument: `` `messages.welcome` needs `:name` ``;
- an argument matches no placeholder: `` `messages.welcome` has no `:nmae` placeholder for this argument ``.

Namespaced keys (`"shop::cart.empty"`) aren't checked. Argument values are anything `ToString`; `count` is any integer.

For keys only known at runtime, use the functions: `laravel_rust_lang::get(key, &[("name", value)])`, `choice(key, count, &params)`, `has(key)`. `locale()` is the current locale, `set_locale("en")` changes it for the rest of the request, and `with_locale("en", future).await` runs a future in another locale (a mail to a user in their language, for example). Outside the application, such as in a bare `tokio::spawn`, `locale()` is `"en"`: wrap spawned work in `with_locale`.

## Localized routes

Register routes inside `route.localized(..)` to serve them in every locale, at translated URLs:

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

Each literal segment is translated with `lang/{locale}/routes.json`, keyed by the segment as written:

```json
{ "products": "tooted", "contact": "kontakt" }
```

A segment missing there uses the fallback locale's translation, else stays as written. `{parameters}` are never translated. With `et` as the unprefixed default locale and `en` in `LANG_LOCALES`, `/products/{product}` is served at:

- `/tooted/{product}`: Estonian. Visiting it sets Estonian and remembers it in the session.
- `/en/products/{product}`: English, likewise.
- `/products/{product}`: the canonical URL, as written. A `GET` redirects (`302`, `X-Robots-Tag: noindex`) to the visitor's language; other methods are served in it.

When a locale's URL is the same as the canonical one (an untranslated route in the unprefixed default locale, such as `/`), the two share one route. A shared URL follows the session's language: framework links such as a login redirect land there whatever the visitor's language, so visiting it doesn't count as a choice. Language switchers link to the switch endpoint for such a locale instead (`alternates` does this for you).

`.middleware(..)` on a localized route applies to every locale's copy.

## URLs: `route!` and `redirect!`

```rust
use laravel::prelude::*;
use laravel_rust_lang::{redirect, route};

route!(products::show, 5)?;                    // `/tooted/5` in `et`, `/en/products/5` in `en`
route!(products::show, 5, locale = "en")?;     // always `/en/products/5`
redirect!(contact::create).with("status", "Sent!");
```

Always import `route` and `redirect` from `laravel_rust_lang` explicitly. `laravel::prelude::*` exports the framework's macros of the same names through a glob import, and an explicit `use` wins over a glob. Without it the code still compiles, but builds the canonical URL, which costs every visitor a redirect and loses the locale. `lang:check` warns about files that use the macros without the import.

The macros take the framework's arguments plus an optional `locale = ..`. A route parameter that is itself named `locale` is passed as `r#locale = value`. For handlers outside `localized`, they build the framework's URL. `route!` returns `laravel::Result<String>` and fails for a locale the route has no URL in.

## Frontend

Share the `lang` prop from the app's Inertia middleware (`src/http/middleware/handle_inertia_requests.rs`):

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

The prop is `lang = { locale, fallback_locale, locales, alternates, messages }`. `messages` holds the current locale's strings over the fallback locale's; `alternates` is the switcher's list: `{ locale, name, url, active }` per locale, `name` being the language's own name (`Eesti`, `English`).

Set the document language in the root view (`resources/views/app.html`), for screen readers, spell checkers and search engines:

```html
<html lang="{{ locale() }}">
```

In components, `useLang()` from `laravel-rust-lang/react` (or `/vue`, `/svelte`) gives `t`, `choice`, `has`, `locale` and `alternates`. Unlike Rust's `has`, the JS `has` is also true for keys that only exist in the fallback locale, since the server merges them into `messages`. See the references for complete switchers.

Every switcher must use plain `<a href>` links, not Inertia's `<Link>` or `router.visit`, so switching is a full page load:

- the root view renders again, updating `<html lang>`, the `hreflang` links and the server-rendered `<head>`;
- every prop is rendered in the new language, not just the ones Inertia would reload;
- Inertia doesn't keep pages of the old language in its history and prefetch caches;
- a `GET /locale/{locale}` link writes the session, so if Inertia prefetching were enabled for it, merely hovering would switch the language.

The switch endpoint returns to the page the user came from, in the new language, using the `Referer` header. It only follows a same-origin `Referer` and otherwise goes to `/`, so don't add `rel="noreferrer"` to switcher links or set a `Referrer-Policy` of `no-referrer`.

## Adding a locale

1. `laravel lang:add de` copies the source locale's files to `lang/de/` (and `lang/de.json`), skipping files that already exist.
2. Add it to `LANG_LOCALES` (`LANG_LOCALES=et,en,de`).
3. Translate the new files, including `lang/de/routes.json` for the URLs and `lang/de/validation.json` for validation.
4. Run `laravel lang:check`.

Validation rule templates have no fallback to another locale: a locale whose `validation.json` lacks a rule's template shows that rule's message in the framework's English. The package only ships `en` and `et`, so a new locale needs every rule template in its own file. Recipe: run `laravel lang:publish` (writes the package's full `lang/en/validation.json`) before `lang:add de`, or copy that file to `lang/de/validation.json` afterwards, then translate every entry and add `attributes` labels.

`laravel lang:publish` copies the package's own files (`validation.json` and `auth.json`, in `en` and `et`) into `lang/en/` and `lang/et/` to edit, skipping files that exist; `--force` overwrites. Both commands take `--path <app root>`. The 403 message comes from the app's `auth.unauthorized` (the published `lang/{locale}/auth.json`), else `lang/vendor/laravel_rust_lang/{locale}/auth.json`, else the package. A published `lang/en/validation.json` makes English validation errors go through the package's renderer: same wording, but no longer byte-for-byte the framework's response. Delete that file if that matters.

## `lang:check` in CI

```sh
laravel lang:check            # or: cargo run -- lang:check
```

It exits `1` on errors: invalid JSON, configured locales without files, keys used in `src/` or `resources/` but missing from the source locale (frontend `t('..')`, `choice('..')`, Svelte `$t('..')`/`$choice('..')`, `lang.t('..')` and template `t('..')` calls), and placeholders that differ from the source locale. Warnings, which still exit `0`: keys missing in other locales, files using `route!`/`redirect!` without importing them from `laravel_rust_lang`, and `lang/vendor/{namespace}/` overrides of a registered package's keys that the package doesn't have or whose placeholders differ from the package's. `--unused` lists source keys nothing references. Rust usage counts `t!("..")`, `laravel_rust_lang::get/choice/has("..")` and `lang::get/choice/has("..")`; a bare `get("..")` imported with `use laravel_rust_lang::get` is too ambiguous to detect, so call it with a path or its key shows as unused. The configured locales come from `--locales et,en`, else `LANG_LOCALES` in the environment or `.env`; CI usually has no `.env`, so pass `--locales` (or set `LANG_LOCALES`) there, or the missing-locale checks have nothing to compare. A template-literal call such as `` t(`status.${name}`) `` marks every key under `status.` as used.

## Limits

- At most 16 locales: each locale's route is a distinct type, numbered at compile time.
- Call `localized` on a route file's top-level router. URIs from an enclosing `prefix` group aren't translated, and the app fails to boot when a localized route ends up served somewhere other than where it was registered.
- Each localized route needs its own handler function. One handler on two localized routes fails at boot, since `route!` couldn't tell which URLs to build.
- `/locale/{locale}` is taken by the switch endpoint.
- Canonical and shared URLs answer differently per visitor (by session, then browser language). A page cache or CDN in front of the app must vary on the session cookie (and `Accept-Language`), or skip those URLs, or it will serve one visitor's language to another.
- The package relies on `#[doc(hidden)]` framework items: `Handler::into_method_router`, `laravel::url::__private` and the `@params` arm of the framework's `route!` macro. Upgrading `laravel-rust` can break them; run `cargo test -p laravel-rust-lang` after every upgrade. A test there also pins the English validation messages to the framework's wording.

## Validation and authorization

Validation errors are translated for every locale whose wording differs from the framework's English, in both the JSON response and the redirect back with errors. Field labels come from `attributes` in `lang/{locale}/validation.json` (`items.*.name` wildcards work), and a rule's `.message("validation.custom.email_taken")` is translated when the key exists. Field names inside lists stay English: `:values` of `required_with`, `required_without_all`, `present_with` and similar, and a multi-field `:other` of `prohibits`. English stays byte-for-byte the framework's own unless the app adds `validation.*` keys. See the crate's README for the file format.
