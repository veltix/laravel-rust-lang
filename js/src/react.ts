import { usePage } from '@inertiajs/react';
import { useMemo } from 'react';

import { createTranslator, type LangProps, type Translator } from './index.js';

/** Translator for the `lang` prop shared by the laravel-rust-lang crate. */
export function useLang(): Translator {
    const { lang } = usePage<{ lang: LangProps }>().props;
    return useMemo(() => createTranslator(lang), [lang]);
}
