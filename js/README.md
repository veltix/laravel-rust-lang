# laravel-rust-lang

Translator for the `lang` prop that the `laravel-rust-lang` Rust crate shares through Inertia, with adapters for React, Vue and Svelte. Placeholder, casing and plural rules match the crate (`:name`, `:Name`, `:NAME`, CLDR plurals via `Intl.PluralRules`), so a string reads the same whether the server or the browser formats it. No runtime dependencies.

## Setup

On the server, share the prop from the app's Inertia middleware:

```rust
props.extend(laravel_rust_lang::inertia_props(request));
```

Then add the package. It isn't on npm yet, so build it from a checkout of the repository next to the app:

```sh
git clone https://github.com/veltix/laravel-rust-lang ../laravel-rust-lang
(cd ../laravel-rust-lang/js && npm ci && npm run build)
npm install ../laravel-rust-lang/js
```

That adds `"laravel-rust-lang": "file:../laravel-rust-lang/js"` to the app's `package.json`. Rebuild after pulling changes, or alias the sources as described under [Development](#development). Once it is published, `npm install laravel-rust-lang` replaces these steps.

The framework packages are optional peer dependencies, needed only for the subpath you import: `react` and `@inertiajs/react` for `laravel-rust-lang/react`, `vue` and `@inertiajs/vue3` for `laravel-rust-lang/vue`, `svelte` 5 and `@inertiajs/svelte` 3 or newer for `laravel-rust-lang/svelte`.

## The `lang` prop

```ts
interface LangProps {
    locale: string; // 'et'
    fallback_locale: string; // 'en'
    locales: string[]; // ['et', 'en']
    messages: Record<string, Entry>; // { 'messages.welcome': 'Tere, :name!', 'messages.apples': { one: ':count õun', other: ':count õuna' } }
    alternates: Alternate[]; // the language switcher
}

interface Alternate {
    locale: string; // 'en'
    name: string; // 'English', the language's own name
    url: string; // the current page in that language, or the /locale/{locale} switch endpoint
    active: boolean; // whether it's the current locale
}
```

`messages` holds the current locale's strings over the fallback locale's, already merged by the server: nested files are flat dotted keys (`messages.welcome`), flat `{locale}.json` keys stay as written (`Documentation`), and plural entries are objects keyed by CLDR category. The crate's `LANG_FRONTEND_FILES` setting limits which files are sent; `routes` and `validation` never are.

## Translator

Every adapter returns a `Translator`:

```ts
interface Translator {
    t(key: string, params?: Record<string, string | number>): string;
    choice(key: string, count: number, params?: Record<string, string | number>): string;
    has(key: string): boolean;
    locale: string;
    alternates: Alternate[];
}
```

```ts
t('messages.welcome', { name: 'mari' }); // 'Tere, mari!'   (':Name' would give 'Mari', ':NAME' 'MARI')
choice('messages.apples', 3); // '3 õuna'   (:count is filled in)
t('missing.key'); // 'missing.key'
has('messages.welcome'); // true
```

- A missing key returns the key.
- `t()` on a plural entry uses its `other` form.
- `count` must be an integer: the Rust side takes an `i64`, so non-integers have no equivalent. A count whose category has no form uses `other`; with no `other` either, the key is returned.
- A plural entry that formats to an empty string returns the key, as in Rust; a plain empty string stays empty.
- Placeholder names match the longest supplied name first, and replaced text isn't scanned again.
- `has(key)` is true for any key in `messages`, which the server has already merged with the fallback locale. Rust's `laravel_rust_lang::has` only looks in the current locale.

Without a framework, build one from the prop yourself:

```ts
import { createTranslator } from 'laravel-rust-lang';

const { t, choice } = createTranslator(page.props.lang);
```

`createTranslator(null)` (or `undefined`) gives an empty translator whose keys translate to themselves, which is also what the adapters return when a page has no `lang` prop.

## React

```tsx
import { useLang } from 'laravel-rust-lang/react';

export default function Welcome({ name }: { name: string }) {
    const { t, choice, locale } = useLang();

    return (
        <h1 lang={locale}>
            {t('messages.welcome', { name })} {choice('messages.apples', 3)}
        </h1>
    );
}
```

`useLang()` reads the prop with Inertia's `usePage()` and returns a memoized translator that changes when the prop does.

## Vue

```vue
<script setup lang="ts">
import { useLang } from 'laravel-rust-lang/vue';

const lang = useLang();
</script>

<template>
    <h1>{{ lang.t('messages.welcome', { name: 'Mari' }) }}</h1>
</template>
```

`useLang()` returns a `ComputedRef<Translator>`: `lang.value.t(..)` in script, `lang.t(..)` in templates, which unwrap refs. For a global `$t` in every template, install the plugin where the Inertia app is created:

```ts
import { LangPlugin } from 'laravel-rust-lang/vue';

createApp({ render: () => h(App, props) })
    .use(plugin)
    .use(LangPlugin)
    .mount(el);
```

```vue
<template>
    <h1>{{ $t('messages.welcome', { name: 'Mari' }) }}</h1>
</template>
```

## Svelte

```svelte
<script lang="ts">
    import { choice, lang, t } from 'laravel-rust-lang/svelte';
</script>

<h1>{$t('messages.welcome', { name: 'Mari' })}</h1>
<p>{$choice('messages.apples', 3)} ({$lang.locale})</p>
```

`lang`, `t` and `choice` are Svelte stores that follow Inertia's rune-based `page`. The module ships as `svelte.svelte.js` because it uses runes, so the app's Svelte Vite plugin compiles it.

## Translated values

Model fields stored with the crate's `Translations` type reach the page as a `{locale: text}` object. Every translator's `translated(value)` picks the current language, with the crate's fallback: current locale, `fallback_locale`, the first non-empty text in `locales` order, then any non-empty text, then `''`. Empty strings count as missing, and `null`, `undefined` or a plain string are accepted.

```tsx
import { useLang } from 'laravel-rust-lang/react';
import type { Translated } from 'laravel-rust-lang';

export default function PostTitle({ post }: { post: { title: Translated } }) {
    const { translated } = useLang();

    return <h1>{translated(post.title)}</h1>;
}
```

Outside a framework adapter, call `translated(value, lang)` with the `lang` prop.

## Language switchers

`alternates` lists one entry per locale, in the server's `LANG_LOCALES` order. Render each as a plain `<a href>`, not Inertia's `<Link>`: switching must be a full page load so the server renders the root view (`<html lang>`, `hreflang` links) and every prop in the new language, and so a `/locale/{locale}` link, which writes the session, can never be prefetched by a hover.

```tsx
import { useLang } from 'laravel-rust-lang/react';

export default function LanguageSwitcher() {
    const { t, alternates } = useLang();

    if (alternates.length < 2) {
        return null;
    }

    return (
        <nav aria-label={t('Language')}>
            <ul className="flex gap-3 text-sm">
                {alternates.map(({ locale, name, url, active }) => (
                    <li key={locale}>
                        <a
                            href={url}
                            hrefLang={locale}
                            lang={locale}
                            aria-current={active ? 'page' : undefined}
                            className={
                                active
                                    ? 'font-semibold text-zinc-900 underline underline-offset-4 dark:text-white'
                                    : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-300 dark:hover:text-white'
                            }
                        >
                            {name}
                        </a>
                    </li>
                ))}
            </ul>
        </nav>
    );
}
```

Inline and dropdown switchers for React, Vue, Svelte and MiniJinja, with the reasoning behind each rule, are in the crate's skill: [`laravel-rust-lang/skills/laravel-rust-lang/references/`](https://github.com/veltix/laravel-rust-lang/tree/main/laravel-rust-lang/skills/laravel-rust-lang/references).

## Development

```sh
npm run build   # tsc into dist/ (prepack runs it)
npx vitest run
```

`exports` point at `dist/`, which isn't committed. An app developed against a local checkout (`"laravel-rust-lang": "file:../laravel-rust-lang/js"`) can alias `laravel-rust-lang` and `laravel-rust-lang/react` to `src/` in its `vite.config.ts` and `tsconfig.json`, so it builds and type-checks without building the package first. Run `npm ci` here too, since the sources resolve their imports from this directory, allow the directory in Vite's `server.fs.allow`, and list the framework packages in `resolve.dedupe` so the app keeps a single React and Inertia.

The tests include the language switchers documented in the crate's skill: `test/fixtures/docs/` holds verbatim copies of the React and Svelte samples (a test fails when they drift from the Markdown), and the Vue samples are compiled straight from `references/vue.md`.

`test/fixtures/formatting.json` is a copy of the crate's `laravel-rust-lang/tests-shared/formatting.json`: `npx vitest run` here and `cargo test -p laravel-rust-lang --test formatting_parity` run the same cases, keeping the two formatters in step, and `cargo test -p laravel-rust-lang --test shared_fixtures` fails when the copies differ.

## License

MIT. See [LICENSE](LICENSE).
