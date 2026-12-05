# laravel-lang

Translator for the `lang` prop that the `laravel-lang` Rust crate shares through Inertia. Placeholder, casing and plural rules match the crate (`:name`, `:Name`, `:NAME`, CLDR plurals via `Intl.PluralRules`); a missing key returns the key. The server already merges the fallback locale into `messages`.

```tsx
import { useLang } from 'laravel-lang/react';

const { t, choice, has, locale, alternates } = useLang();
t('contact.title');
t('greeting', { name: 'Mari' });
choice('cart.items', 3); // :count is filled in
```

`count` must be an integer (the Rust side takes an `i64`; non-integers have no equivalent). A plural entry that formats to an empty string returns the key, as in Rust; a plain empty string stays empty.

```ts
// Vue (@inertiajs/vue3): const lang = useLang(); lang.value.t('key')   |  app.use(LangPlugin) gives $t() in templates
import { LangPlugin, useLang } from 'laravel-lang/vue';
```

```svelte
<!-- Svelte 5 (@inertiajs/svelte >=3, rune-based page) -->
<script>
    import { t, choice, lang } from 'laravel-lang/svelte';
</script>
<h1>{$t('contact.title')}</h1>
```

`laravel-lang/svelte` ships as `svelte.svelte.js` (it uses runes), so your Svelte bundler plugin compiles it. Framework-free: `createTranslator(lang)` from `laravel-lang`. The framework packages (`react`/`@inertiajs/react`, `vue`/`@inertiajs/vue3`, `svelte`/`@inertiajs/svelte`) are optional peer dependencies, needed only for the matching subpath.

Svelte support needs `@inertiajs/svelte` >= 3 (rune-based `page`); `lang`, `t` and `choice` fall back to an empty translator (keys translate to themselves) when the page has no `lang` prop.

## Packaging

If the app consumes this package through `file:` and you run `npm install` at the app root, it can prune this package's `node_modules`; run `rm -rf node_modules && npm install` in `packages/laravel-lang-js` afterwards.


`exports` point at `dist/` (`npm run build` runs `tsc`; `prepack` does it for you). Inside the playground app, `vite.config.ts` and `tsconfig.json` alias `laravel-lang` to `src/`, so the app builds and type-checks without building the package first. `dist/` is not committed.

The shared fixture `packages/laravel-lang-macros/tests-shared/formatting.json` is run by both `npx vitest run` here and `cargo test -p laravel-lang --test formatting_parity`.
