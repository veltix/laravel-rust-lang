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
