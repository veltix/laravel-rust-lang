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
    timezone?: string; // 'Europe/Tallinn': the zone formatDate and friends show timestamps in (default UTC)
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

## Formatting

Dates, numbers and money in the page's language, on `Intl`, matching the crate's `fmt` module and its MiniJinja filters. Every adapter's translator has the functions below; the standalone exports of the same names take `lang` (the `lang` prop) as their last argument.

| Function | Result |
| --- | --- |
| `formatDate(value, style?)`, `formatTime(value, style?)`, `formatDateTime(value, style?)` | `style` is `'short'`, `'medium'` (the default; `'short'` for `formatTime`), `'long'` or `'full'`. |
| `formatRelative(value, now?)` | "2 days ago", "in 3 hours": numeric, whole units, from `now` (the clock by default), with the crate's thresholds. |
| `formatNumber(n, digits?)` | At most 3 fraction digits, or exactly `digits` (up to 100). |
| `formatPercent(ratio)` | `0.256` is `26%`. |
| `formatFileSize(bytes)` | 1024-based `B` to `TB`: "1.2 MB". |
| `formatCurrency(amount, code)` | `code` is an ISO 4217 code in either case; the currency's own fraction digits. |

```ts
import { createTranslator, formatCurrency, type LangProps } from 'laravel-rust-lang';

declare const lang: LangProps; // page.props.lang: locale 'et', timezone 'Europe/Tallinn'

const { formatDate, formatDateTime, formatRelative, formatNumber, formatPercent, formatFileSize } = createTranslator(lang);

export const shown = [
    formatDate('2026-12-06T22:30:00Z'), // '7. dets 2026'  (a timestamp shows in lang.timezone)
    formatDateTime('2026-12-06T22:30:00Z', 'short'), // '07.12.26, 00:30'
    formatRelative('2026-12-04T12:00:00Z', new Date('2026-12-06T12:00:00Z')), // '2 päeva eest'
    formatNumber(1234.5), // '1234,5'
    formatNumber(1.23456, 2), // '1,23'
    formatPercent(0.256), // '26%'
    formatFileSize(1_258_291), // '1,2 MB'
    formatCurrency(1234.5, 'EUR', lang), // '1234,50 €'
];

// Numbers are Unix seconds, not milliseconds: `Date.now() / 1000`, or pass a `Date`.
export const fromSeconds = formatDate(1_796_596_200); // '7. dets 2026'
```

- **Values.** A date is a `Date`, **Unix seconds** (a number, as the Rust side serializes), or the text Jiff writes: a timestamp, a zoned value, a civil date and time or a civil date. Do not pass `Date.now()`, which is milliseconds. A number is a `number`, a `bigint` or numeric text.
- **Zones.** `lang.timezone` (the crate's `LANG_TIMEZONE`) is the zone timestamps, and zoned values in `UTC`, show in; other zoned values keep their zone and civil values show as written. A zoned string without a UTC offset isn't formatted (it would otherwise read in the browser's zone) and comes back as written. Years outside four digits (extended years) aren't supported.
- **Soft failure.** A value that can't be read comes back as written (`null` and `undefined` as an empty string); nothing throws. An unknown locale or time zone falls back to `fallback_locale`, then the browser's, and to UTC.
- **Browsers.** Needs `Intl.NumberFormat` v3: Chrome 106+, Safari 15.4+, Firefox 116+, Node 20+.
- **Same as Rust, nearly.** The parity tests run 169 shared cases through both sides. Two differences are known: `en` times put U+202F before AM/PM in Rust, where current Chrome and Node use a plain space (U+0020), and the Estonian long date is `6. detsember 2026` in browsers but `6 detsember 2026` from ICU4X. When a string must match the server's exactly, render it on the server and send it as a prop.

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

The formatting sample above is a verbatim copy in `test/fixtures/docs/formatting.ts` (also checked against the skill's `references/formatting.md`).

`test/fixtures/formatting-intl.json` is the shared fixture for the formatters, a copy of the crate's `laravel-rust-lang/tests-shared/formatting-intl.json`, run by `npx vitest run` here and `cargo test -p laravel-rust-lang --test fmt_parity`.

`test/fixtures/formatting.json` is a copy of the crate's `laravel-rust-lang/tests-shared/formatting.json`: `npx vitest run` here and `cargo test -p laravel-rust-lang --test formatting_parity` run the same cases, keeping the two formatters in step, and `cargo test -p laravel-rust-lang --test shared_fixtures` fails when the copies differ.

## License

MIT. See [LICENSE](LICENSE).
