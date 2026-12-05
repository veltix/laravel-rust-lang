import { page } from '@inertiajs/svelte';
import { derived, readable, type Readable } from 'svelte/store';

import { createTranslator, type LangProps, type Translator } from './index.js';

/** Store holding the translator for the `lang` prop; tracks Inertia's rune-based `page`. */
export const lang: Readable<Translator> = readable<Translator>(createTranslator(null), (set) =>
    $effect.root(() => {
        $effect.pre(() => set(createTranslator(current())));
    }),
);

/** `$t('key', { name })` */
export const t: Readable<Translator['t']> = derived(lang, (translator) => translator.t);

/** `$choice('key', 3)` */
export const choice: Readable<Translator['choice']> = derived(lang, (translator) => translator.choice);

function current(): LangProps | undefined {
    return page?.props?.lang as LangProps | undefined;
}
