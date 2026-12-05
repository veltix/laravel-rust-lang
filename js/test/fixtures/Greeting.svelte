<script lang="ts">
    import { choice, lang, t } from '../../src/svelte.svelte';
</script>

<p>{$t('hi', { name: 'mari' })} | {$choice('apples', 2)} | {$lang.locale}</p>
