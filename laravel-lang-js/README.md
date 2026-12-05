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

Framework-free: `createTranslator(lang)` from `laravel-lang`. `react` and `@inertiajs/react` are optional peer dependencies, needed only for `laravel-lang/react`.

## Packaging

`exports` point at `dist/` (`npm run build` runs `tsc`; `prepack` does it for you). Inside the playground app, `vite.config.ts` and `tsconfig.json` alias `laravel-lang` to `src/`, so the app builds and type-checks without building the package first. `dist/` is not committed.

The shared fixture `packages/laravel-lang-macros/tests-shared/formatting.json` is run by both `npx vitest run` here and `cargo test -p laravel-lang --test formatting_parity`.
