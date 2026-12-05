# Language switcher: React (Inertia)

Needs `laravel_rust_lang::inertia_props(request)` in the app's `HandleInertiaRequests::share` (see the skill) and the `laravel-rust-lang` npm package.

`useLang()` from `laravel-rust-lang/react` reads the shared `lang` prop and returns `{ t, choice, has, locale, alternates }`. `alternates` has one entry per locale in `LANG_LOCALES` order:

```ts
{ locale: 'et', name: 'Eesti', url: 'https://example.com/tooted/5', active: true }
```

`url` is the current page in that language (query string kept) on a localized route, and the `/locale/{locale}` switch endpoint elsewhere. Both work as plain links.

## Rules every switcher follows

- Plain `<a href>`, never Inertia's `<Link>` or `router.visit`. Switching must be a full page load: it re-renders the root view (`<html lang>`, `hreflang` links), renders every prop in the new language, and keeps old-language pages out of Inertia's history and prefetch caches. A switch endpoint link also writes the session, so if Inertia prefetching were enabled for it, merely hovering would change the language.
- No `rel="noreferrer"`: the switch endpoint returns to the page in the `Referer` header.
- `hrefLang` and `lang` on each link: each name is written in its own language, so screen readers pronounce it correctly.
- `aria-current="page"` on the current language, which also gets a visual difference besides color.
- An `aria-label` on the `<nav>`, translated with `t()`, so the landmark is announced as the language menu.
- Text colors with at least 4.5:1 contrast. Avoid light grays such as Tailwind's `zinc-400` on white (2.6:1).
- Nothing to show with fewer than two languages.

Add the label to the flat language files: `lang/en.json` `{ "Language": "Language" }`, `lang/et.json` `{ "Language": "Keel" }`. A missing key would show the key itself, which here reads fine, but `lang:check` reports keys missing from the source locale.

## Inline links

`resources/js/components/LanguageSwitcher.tsx`:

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

## Dropdown

A native `<details>` disclosure: keyboard and screen reader support with no state to manage, and the options stay real links. Don't use a `<select>` that navigates on change; that changes the page while a keyboard user is still moving through the options.

`resources/js/components/LanguageMenu.tsx`:

```tsx
import { useLang } from 'laravel-rust-lang/react';

export default function LanguageMenu() {
    const { t, alternates } = useLang();
    const current = alternates.find((alternate) => alternate.active);

    if (alternates.length < 2 || !current) {
        return null;
    }

    return (
        <nav aria-label={t('Language')} className="relative text-sm">
            <details>
                <summary className="cursor-pointer rounded-md px-3 py-1.5 text-zinc-900 hover:bg-zinc-100 dark:text-white dark:hover:bg-zinc-800">
                    <span lang={current.locale}>{current.name}</span>
                </summary>
                <ul className="absolute right-0 z-10 mt-1 min-w-36 rounded-md border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900">
                    {alternates.map(({ locale, name, url, active }) => (
                        <li key={locale}>
                            <a
                                href={url}
                                hrefLang={locale}
                                lang={locale}
                                aria-current={active ? 'page' : undefined}
                                className={
                                    active
                                        ? 'block px-3 py-1.5 font-semibold text-zinc-900 dark:text-white'
                                        : 'block px-3 py-1.5 text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800'
                                }
                            >
                                {name}
                            </a>
                        </li>
                    ))}
                </ul>
            </details>
        </nav>
    );
}
```

## Translating in components

```tsx
import { useLang } from 'laravel-rust-lang/react';

export default function Greeting({ name, count }: { name: string; count: number }) {
    const { t, choice } = useLang();

    return (
        <p>
            {t('messages.welcome', { name })} {choice('messages.apples', count)}
        </p>
    );
}
```

`t(key, params)` and `choice(key, count, params)` work like the Rust side: `:name`, `:Name`, `:NAME` placeholders, CLDR plural forms, `:count` filled from `count`, and a missing key returns the key. `messages` only holds the files `LANG_FRONTEND_FILES` allows (all app files except `routes` and `validation` by default).
