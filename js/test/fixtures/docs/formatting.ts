import { createTranslator, formatCurrency, type LangProps } from 'laravel-rust-lang';

declare const lang: LangProps; // page.props.lang: locale 'et', timezone 'Europe/Tallinn'

const { formatDate, formatDateTime, formatRelative, formatNumber, formatPercent, formatFileSize } = createTranslator(lang);

export const shown = [
    formatDate('2026-12-06T22:30:00Z'), // '7. dets 2026'  (a timestamp shows in lang.timezone)
    formatDateTime('2026-12-06T22:30:00Z', 'short'), // '07.12.26, 00:30'
    formatRelative('2026-12-04T12:00:00Z', new Date('2026-12-06T12:00:00Z')), // '2 päeva eest'
    formatNumber(1234.5), // '1234,5'
    formatNumber(1.23456, 2), // '1,23'
    formatPercent(0.256), // '26%'
    formatFileSize(1_258_291), // '1,2 MB'
    formatCurrency(1234.5, 'EUR', lang), // '1234,50 €'
];

// Numbers are Unix seconds, not milliseconds: `Date.now() / 1000`, or pass a `Date`.
export const fromSeconds = formatDate(1_796_596_200); // '7. dets 2026'
