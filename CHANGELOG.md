# Changelog

All notable changes to `laravel-rust-lang`, `laravel-rust-lang-macros` and the `laravel-rust-lang` npm package are documented here. The project follows [Semantic Versioning](https://semver.org/).

## 0.2.0 (Unreleased)

### Crate (`laravel-rust-lang`)

- `Translations`: one text per language in a single JSON column, with a fallback chain (current locale, fallback locale, `LANG_LOCALES` order, any text), `get`, `get_in`, `get_or_fallback_in`, `set`, `has` and `locales`. Empty strings count as missing.
- New `database` cargo feature (plus `database-sqlite`, `database-postgres` and `database-mysql` passthroughs, which `laravel-rust-lang` needs because `database` alone selects no driver): `Translations` as a model column and a validated input field, and `Post::title.locale("et")` (`TranslatedColumn`) for per-language queries.
- Validation rules for `Translations` fields: `required_default_locale()`, `required_locales()`, `known_locales()`, `max_length(n)`, and `per_locale` for per-language `title.en` errors, with messages in `translations.json` (English, Estonian), copied by `lang:publish`.
- MiniJinja `translated` filter.
- Per-language slugs (`database` feature): `#[sluggable(from = title)]` above `#[model]` fills a `Translations` slug column, unique per language, with options `to`, `on_update = keep | regenerate`, `param`, `fallback` and `reserved`; `slug::slugify`, the `Sluggable` trait and `generate_on_create` / `generate_on_update` / `unique_slug` for models with their own hooks.
- `slug::Localized<M>` finds a record by the slug in the URL's language, answers `404` for unknown slugs and `301` from another language's slug to the right one, keeping the query string.
- `Translations` is a `RouteParam`: `route!`, `redirect!` and the template `route()` use the target language's slug. The language switcher, `hreflang` and the Inertia `lang` prop use each language's own slug, and `publish_alternates(&request)` does the same for field-placeholder routes that don't use `Localized`.
- Domains per language: `LANG_DOMAINS=et=example.ee,en=example.com` serves each language from its own domain with the same `localized` routes and no `/{locale}` prefixes. The domain's locale is authoritative (session, `PreferredLocale` and `Accept-Language` only apply on other hosts), `LANG_PREFIX_DEFAULT_LOCALE` and `LANG_DETECT_ON_ROOT` are ignored, and a host that isn't a locale domain redirects canonical URLs to the negotiated locale's domain. Boot fails on a missing, unknown or duplicate locale or host, an invalid host, or hosts differing only by port.
- `route!`, `redirect!`, template `route()`, the language switcher, `hreflang` and the Inertia `lang` prop give absolute URLs on the target domain, and `GET /locale/{locale}` switches to it, following a `Referer` from the current origin or any locale domain. In production, `trust_hosts` replaces its default and must list `APP_URL`'s host and every locale domain.
- Dates and numbers, with the new default `fmt` feature (`laravel_rust_lang::fmt`, CLDR data through ICU4X): `date`, `time`, `datetime` with `Style::{Short, Medium, Long, Full}`, `for_humans`, `number`, `number_with`, `percent`, `file_size` and `currency`, each with an `_in(locale, ..)` variant, for `Timestamp`, `ZonedDateTime`, `civil::DateTime` and `civil::Date`. `for_humans` follows `laravel::now()`. Nothing panics, and unknown locales use the fallback locale, else ICU root.
- `LANG_TIMEZONE` (IANA name, default `UTC`, invalid names fail at boot) is the zone timestamps, and zoned values in UTC, show in. **`LangConfig` has a new public field, `timezone`**: code that builds a `LangConfig` with a struct literal needs it.
- MiniJinja filters `date_local`, `time_local`, `datetime_local`, `for_humans_local`, `number`, `percent`, `file_size` and `currency`. They accept ISO 8601 text or Unix seconds and show unreadable values as they are.
- The Inertia `lang` prop carries `timezone`.
- API routes follow the domain's locale in domain mode (path mode keeps `Accept-Language`).
- Adds about 0.94 MiB to a release binary; `default-features = false` leaves `fmt` out. It needs `icu_experimental`, pinned to `=0.7.0` (unstable), which can conflict with applications depending on another ICU version. `-u-nu-` numbering systems aren't supported. ICU4X writes the Estonian long date without the dot browsers write (`6 detsember 2026`), and `en` AM/PM with U+202F; see the README.
- Fixed a broken intra-doc link that failed `cargo doc` with warnings denied when the `database` feature is off.

### npm package (`laravel-rust-lang`)

- `translated(value, lang)` and `translated(value)` on every adapter's translator (`useLang()`).
- Formatters on every translator and as standalone exports: `formatDate`, `formatTime`, `formatDateTime`, `formatRelative`, `formatNumber`, `formatPercent`, `formatFileSize` and `formatCurrency`, on `Intl` and `lang.timezone`. Dates given as numbers are Unix seconds. Needs `Intl.NumberFormat` v3 (Chrome 106+, Safari 15.4+, Firefox 116+, Node 20+).

## 0.1.0 (Unreleased)

First release.

### Crate (`laravel-rust-lang`)

- `LangServiceProvider` with `LangConfig` from `LANG_*` environment variables; defaults to English only (`LANG_DEFAULT_LOCALE=en`, `LANG_LOCALES=en`, `LANG_FALLBACK_LOCALE=en`). Configuration, language files and localized routes are validated at boot.
- JSON language files under `lang/` embedded with `lang_files!`: flat `{locale}.json`, nested files, CLDR plural entries, `:name` / `:Name` / `:NAME` placeholders, package namespaces (`add_namespace`) with `lang/vendor/{namespace}/` overrides.
- `t!` macro checking keys, placeholders and plural counts at compile time; `get`, `choice`, `has`, `locale`, `set_locale` and `with_locale` at runtime.
- Locale resolution for web requests (localized URL, session, `PreferredLocale` hook, `Accept-Language`, default) and API requests (`Accept-Language`, default). An explicit choice is remembered in the session under `laravel_rust_lang.locale`.
- Localized routes served once per locale at translated URLs, optional default-locale prefix, root language detection, `hreflang` / `og:locale` head tags, and locale-aware `route!` / `redirect!`.
- Language switcher data (`alternates`), the `GET /locale/{locale}` switch endpoint, `inertia_props` for Inertia (`inertia` feature) and MiniJinja functions (`minijinja` feature).
- Translated validation messages (JSON `422` and flashed redirect errors), with an English catalog pinned to the framework's wording and an Estonian one, and the translated `403` "This action is unauthorized." message.
- `lang:add`, `lang:publish` and `lang:check` console commands.
- An agent skill in `skills/laravel-rust-lang/` with copy-paste language switchers for React, Vue, Svelte and MiniJinja.

### npm package (`laravel-rust-lang`)

- `createTranslator` for the shared `lang` prop, with placeholder, casing and plural rules matching the crate.
- Adapters: `laravel-rust-lang/react` (`useLang`), `laravel-rust-lang/vue` (`LangPlugin`, `useLang`) and `laravel-rust-lang/svelte` (`lang`, `t`, `choice` stores).
