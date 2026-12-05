import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

import { mount } from '@vue/test-utils';
import { compileScript, parse } from 'vue/compiler-sfc';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { reactive, type Component } from 'vue';

import type { LangProps } from '../src/index';
import { docsLang, expectSwitcher, referenceBlocks, singleLanguage } from './fixtures/docs/lang';

const page = reactive({ props: { lang: docsLang as LangProps } });
vi.mock('@inertiajs/vue3', () => ({ usePage: () => page }));

let dir: string;
const components: Component[] = [];

/** Compiles each `vue` block of references/vue.md as a single-file component. */
beforeAll(async () => {
    dir = await mkdtemp(resolve(__dirname, 'fixtures/docs/vue-'));
    const blocks = (await referenceBlocks('vue.md', 'vue')).filter((block) => block.includes('<script setup'));
    for (const [index, block] of blocks.entries()) {
        const { descriptor, errors } = parse(block, { filename: `Sample${index}.vue` });
        expect(errors).toEqual([]);
        const script = compileScript(descriptor, { id: `sample-${index}`, inlineTemplate: true });
        const file = resolve(dir, `Sample${index}.ts`);
        await writeFile(file, script.content);
        components.push((await import(/* @vite-ignore */ file)).default);
    }
});

afterAll(async () => {
    await rm(dir, { recursive: true, force: true });
});

describe('vue reference samples', () => {
    it('has the inline links, dropdown and translating samples', () => {
        expect(components).toHaveLength(3);
    });

    it.each([0, 1])('switcher %i renders every language', (index) => {
        page.props.lang = docsLang;
        expectSwitcher(mount(components[index]).element.parentElement!);
    });

    it('dropdown summarizes the current language', () => {
        page.props.lang = docsLang;
        expect(mount(components[1]).find('summary').html()).toContain('<span lang="et">Eesti</span>');
    });

    it.each([0, 1])('switcher %i renders nothing for one language', (index) => {
        page.props.lang = singleLanguage;
        expect(mount(components[index]).find('nav').exists()).toBe(false);
    });

    it('translates in components', () => {
        page.props.lang = docsLang;
        expect(mount(components[2], { props: { name: 'Mari', count: 3 } }).text()).toBe('Tere, Mari! 3 õuna');
    });
});
