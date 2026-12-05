# Language switcher: Svelte (Inertia)

Needs `laravel_rust_lang::inertia_props(request)` in the app's `HandleInertiaRequests::share` (see the skill), Svelte 5 with `@inertiajs/svelte` 3 or newer, and the `laravel-rust-lang` npm package.

`laravel-rust-lang/svelte` exports three stores that follow the shared `lang` prop: `lang` (the translator: `{ t, choice, has, locale, alternates }`), `t` and `choice`. Read them with `$`: `$t('key')`, `$lang.alternates`. `alternates` has one entry per locale in `LANG_LOCALES` order:

```ts
{ locale: 'et', name: 'Eesti', url: 'https://example.com/tooted/5', active: true }
```

`url` is the current page in that language (query string kept) on a localized route, and the `/locale/{locale}` switch endpoint elsewhere. Both work as plain links.

The module ships as `svelte.svelte.js` because it uses runes, so the app's Svelte Vite plugin compiles it.

## Rules every switcher follows

- Plain `<a href>`, never Inertia's `<Link>`, `use:inertia` or `router.visit`. Switching must be a full page load: it re-renders the root view (`<html lang>`, `hreflang` links), renders every prop in the new language, and keeps old-language pages out of Inertia's history and prefetch caches. A switch endpoint link also writes the session, so if Inertia prefetching were enabled for it, merely hovering would change the language.
- No `rel="noreferrer"`: the switch endpoint returns to the page in the `Referer` header.
- `hreflang` and `lang` on each link: each name is written in its own language, so screen readers pronounce it correctly.
- `aria-current="page"` on the current language, which also gets a visual difference besides color.
- An `aria-label` on the `<nav>`, translated with `t()`, so the landmark is announced as the language menu.
- Text colors with at least 4.5:1 contrast. Avoid light grays such as Tailwind's `zinc-400` on white (2.6:1).
- Nothing to show with fewer than two languages.

Add the label to the flat language files: `lang/en.json` `{ "Language": "Language" }`, `lang/et.json` `{ "Language": "Keel" }`. A missing key would show the key itself, which here reads fine, but `lang:check` reports keys missing from the source locale.

## Inline links

`resources/js/components/LanguageSwitcher.svelte`:

```svelte
<script lang="ts">
    import { lang, t } from 'laravel-rust-lang/svelte';
</script>

{#if $lang.alternates.length > 1}
    <nav aria-label={$t('Language')}>
        <ul class="flex gap-3 text-sm">
            {#each $lang.alternates as alternate (alternate.locale)}
                <li>
                    <a
                        href={alternate.url}
                        hreflang={alternate.locale}
                        lang={alternate.locale}
                        aria-current={alternate.active ? 'page' : undefined}
                        class={alternate.active
                            ? 'font-semibold text-zinc-900 underline underline-offset-4 dark:text-white'
                            : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-300 dark:hover:text-white'}
                    >
                        {alternate.name}
                    </a>
                </li>
            {/each}
        </ul>
    </nav>
{/if}
```

## Dropdown

A native `<details>` disclosure: keyboard and screen reader support with no state to manage, and the options stay real links. Don't use a `<select>` that navigates on change; that changes the page while a keyboard user is still moving through the options.

`resources/js/components/LanguageMenu.svelte`:

```svelte
<script lang="ts">
    import { lang, t } from 'laravel-rust-lang/svelte';

    const current = $derived($lang.alternates.find((alternate) => alternate.active));
</script>

{#if $lang.alternates.length > 1 && current}
    <nav aria-label={$t('Language')} class="relative text-sm">
        <details>
            <summary
                class="cursor-pointer rounded-md px-3 py-1.5 text-zinc-900 hover:bg-zinc-100 dark:text-white dark:hover:bg-zinc-800"
            >
                <span lang={current.locale}>{current.name}</span>
            </summary>
            <ul
                class="absolute right-0 z-10 mt-1 min-w-36 rounded-md border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
            >
                {#each $lang.alternates as alternate (alternate.locale)}
                    <li>
                        <a
                            href={alternate.url}
                            hreflang={alternate.locale}
                            lang={alternate.locale}
                            aria-current={alternate.active ? 'page' : undefined}
                            class={alternate.active
                                ? 'block px-3 py-1.5 font-semibold text-zinc-900 dark:text-white'
                                : 'block px-3 py-1.5 text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800'}
                        >
                            {alternate.name}
                        </a>
                    </li>
                {/each}
            </ul>
        </details>
    </nav>
{/if}
```

## Translating in components

```svelte
<script lang="ts">
    import { choice, t } from 'laravel-rust-lang/svelte';

    let { name, count }: { name: string; count: number } = $props();
</script>

<p>{$t('messages.welcome', { name })} {$choice('messages.apples', count)}</p>
```

`t(key, params)` and `choice(key, count, params)` work like the Rust side: `:name`, `:Name`, `:NAME` placeholders, CLDR plural forms, `:count` filled from `count`, and a missing key returns the key. `messages` only holds the files `LANG_FRONTEND_FILES` allows (all app files except `routes` and `validation` by default). Without a `lang` prop on the page, every key translates to itself and `alternates` is empty.
