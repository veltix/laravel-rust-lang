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
