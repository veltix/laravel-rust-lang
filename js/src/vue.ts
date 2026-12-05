import { usePage } from '@inertiajs/vue3';
import { computed, type ComputedRef, type Plugin } from 'vue';

import { createTranslator, type LangProps, type Params, type Translator } from './index.js';

/** Reactive translator for the `lang` prop shared by the laravel-rust-lang crate. */
export function useLang(): ComputedRef<Translator> {
    const page = usePage<{ lang: LangProps }>();
    return computed(() => createTranslator(page.props?.lang));
}

/** Installs a global `$t(key, params)` for templates. */
export const LangPlugin: Plugin = {
    install(app) {
        const translator = useLang();
        app.config.globalProperties.$t = (key: string, params?: Params) => translator.value.t(key, params);
    },
};

declare module 'vue' {
    interface ComponentCustomProperties {
        $t: (key: string, params?: Params) => string;
    }
}
