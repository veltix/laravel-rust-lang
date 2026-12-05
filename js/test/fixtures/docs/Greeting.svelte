<script lang="ts">
    import { choice, t } from 'laravel-rust-lang/svelte';

    let { name, count }: { name: string; count: number } = $props();
</script>

<p>{$t('messages.welcome', { name })} {$choice('messages.apples', count)}</p>
