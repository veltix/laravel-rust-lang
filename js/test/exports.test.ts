import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';

const root = resolve(__dirname, '..');

describe('package exports', () => {
    beforeAll(() => {
        execFileSync('npm', ['run', 'build'], { cwd: root, stdio: 'pipe' });
    }, 60_000);

    it.each(['laravel-rust-lang', 'laravel-rust-lang/react', 'laravel-rust-lang/vue', 'laravel-rust-lang/svelte'])(
        'resolves %s through package exports to a built file',
        (specifier) => {
            const out = execFileSync(
                'node',
                ['--input-type=module', '-e', `console.log(import.meta.resolve(${JSON.stringify(specifier)}))`],
                { cwd: root, encoding: 'utf8' },
            ).trim();
            expect(out).toContain('/dist/');
            expect(existsSync(fileURLToPath(out))).toBe(true);
        },
    );
});
