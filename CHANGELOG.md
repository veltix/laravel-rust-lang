# Changelog

All notable changes to `laravel-rust-lang`, `laravel-rust-lang-macros` and the `laravel-rust-lang` npm package are documented here. The project follows [Semantic Versioning](https://semver.org/).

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
