import { fileURLToPath } from 'node:url';

import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

const source = (file: string) => fileURLToPath(new URL(`src/${file}`, import.meta.url));

export default defineConfig({
    plugins: [svelte()],
    resolve: {
        conditions: ['browser'],
        // The documented samples import the package by name; test them against the sources.
        alias: [
            { find: /^laravel-rust-lang$/, replacement: source('index.ts') },
            { find: /^laravel-rust-lang\/react$/, replacement: source('react.ts') },
            { find: /^laravel-rust-lang\/vue$/, replacement: source('vue.ts') },
            { find: /^laravel-rust-lang\/svelte$/, replacement: source('svelte.svelte.ts') },
        ],
    },
    test: { environment: 'jsdom', globals: true },
});
