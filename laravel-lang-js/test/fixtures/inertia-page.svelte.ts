import type { LangProps } from '../../src/index';

export const initial: LangProps = {
    locale: 'et',
    fallback_locale: 'en',
    locales: ['et', 'en'],
    messages: { hi: 'Tere :Name', apples: { one: ':count õun', other: ':count õuna' } },
    alternates: [],
};

export const page = $state({ props: { lang: initial } });
