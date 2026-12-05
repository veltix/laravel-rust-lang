import { mount } from '@vue/test-utils';
import { nextTick, reactive } from 'vue';
import { describe, expect, it, vi } from 'vitest';

import type { LangProps } from '../src/index';
import { LangPlugin, useLang } from '../src/vue';

const page = reactive({
    props: {
        lang: {
            locale: 'et',
            fallback_locale: 'en',
            locales: ['et', 'en'],
            messages: { hi: 'Tere :Name', apples: { one: ':count õun', other: ':count õuna' } },
            alternates: [],
        } as LangProps,
    },
});
vi.mock('@inertiajs/vue3', () => ({ usePage: () => page }));

const Greeting = {
    setup() {
        const lang = useLang();
        return { lang };
    },
    template: `<p>{{ lang.t('hi', { name: 'mari' }) }} | {{ lang.choice('apples', 2) }} | {{ lang.locale }} | {{ $t('hi', { name: 'x' }) }}</p>`,
};

describe('vue adapter', () => {
    it('translates from the shared lang prop and reacts to changes', async () => {
        const wrapper = mount(Greeting, { global: { plugins: [LangPlugin] } });
        expect(wrapper.text()).toBe('Tere Mari | 2 õuna | et | Tere X');

        page.props.lang = {
            ...page.props.lang,
            locale: 'en',
            messages: { hi: 'Hello :Name', apples: { one: ':count apple', other: ':count apples' } },
        };
        await nextTick();
        expect(wrapper.text()).toBe('Hello Mari | 2 apples | en | Hello X');
    });
});
