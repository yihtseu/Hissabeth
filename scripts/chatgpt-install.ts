import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdir, mkdtemp, rename, rm, writeFile } from 'node:fs/promises';
import { delimiter, dirname, join } from 'node:path';
import { gunzipSync } from 'node:zlib';

/** The DevKit commit this app is written against. */
const REVISION = '0a36fefeb913055c8c7a1a29b63d82b96b2e841a';
const ARCHIVE = `https://codeload.github.com/openai/sign-in-with-chatgpt-devkit/tar.gz/${REVISION}`;
const MAX_ARCHIVE = 32 << 20;

/** The regular files of a tar archive, by path below its single top directory. */
function untar(archive: Buffer): Map<string, Buffer> {
    const files = new Map<string, Buffer>();
    const text = (start: number, length: number) =>
        archive.toString('utf8', start, start + length).replace(/\0.*$/s, '');
    for (let at = 0; at + 512 <= archive.length;) {
        const name = text(at, 100);
        if (!name) break;
        const size = parseInt(text(at + 124, 12).trim() || '0', 8);
        const type = text(at + 156, 1);
        const prefix = text(at + 345, 155);
        if (type === '0' || type === '') {
            const path = (prefix ? `${prefix}/${name}` : name).split('/').slice(1).join('/');
            files.set(path, archive.subarray(at + 512, at + 512 + size));
        }
        at += 512 + Math.ceil(size / 512) * 512;
    }
    return files;
}

function run(step: string, program: string, args: string[], cwd: string, shell = false): void {
    const result = spawnSync(program, args, {
        cwd,
        shell,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
        timeout: 600_000,
        windowsHide: true,
    });
    if (result.error) throw new Error(`${step} failed: ${result.error.message}`);
    if (result.status !== 0) {
        const output = `${result.stdout}\n${result.stderr}`
            .trim()
            .split('\n')
            .slice(-12)
            .join('\n');
        throw new Error(`${step} failed:\n${output}`);
    }
}

/** A program on PATH, as the file to start. */
function onPath(name: string): string | undefined {
    const suffixes = process.platform === 'win32' ? ['.exe', '.cmd'] : [''];
    for (const directory of (process.env.PATH ?? '').split(delimiter))
        for (const suffix of suffixes) {
            const path = join(directory, name + suffix);
            if (directory && existsSync(path)) return path;
        }
}

/** Installs the dependencies with the npm of this Node.js, else npm, bun or pnpm on PATH. */
function installDependencies(cwd: string): void {
    const step = 'Install the ChatGPT component dependencies';
    const node = dirname(process.execPath);
    const cli = [
        join(node, 'node_modules', 'npm', 'bin', 'npm-cli.js'),
        join(node, '..', 'lib', 'node_modules', 'npm', 'bin', 'npm-cli.js'),
    ].find((path) => existsSync(path));
    if (cli) {
        run(step, process.execPath, [cli, 'install', '--ignore-scripts', '--no-audit'], cwd);
        return;
    }
    const manager = ['npm', 'bun', 'pnpm'].map(onPath).find(Boolean);
    if (!manager)
        throw new Error(`${step} failed: npm was not found. It ships with Node.js; install it.`);
    // A .cmd launcher only starts through the shell, which needs the path quoted.
    const shell = manager.endsWith('.cmd');
    run(step, shell ? `"${manager}"` : manager, ['install', '--ignore-scripts'], cwd, shell);
}

/**
 * Fetches the Sign in with ChatGPT DevKit from OpenAI's repository and its
 * dependencies from npm, builds it, and moves it into `destination`. Nothing
 * is left at `destination` unless every step succeeds.
 */
export async function installChatGPT(destination: string): Promise<void> {
    const response = await fetch(ARCHIVE, { signal: AbortSignal.timeout(120_000) });
    if (!response.ok) throw new Error(`Download the ChatGPT DevKit: HTTP ${response.status}`);
    const packed = Buffer.from(await response.arrayBuffer());
    if (packed.length > MAX_ARCHIVE) throw new Error('The ChatGPT DevKit archive is too large');
    const files = untar(gunzipSync(packed, { maxOutputLength: MAX_ARCHIVE * 4 }));
    const manifest = files.get('packages/local/package.json');
    if (!manifest) throw new Error('The ChatGPT DevKit archive has no packages/local');
    const { dependencies } = JSON.parse(manifest.toString('utf8')) as {
        dependencies: Record<string, string>;
    };

    const parent = dirname(destination);
    await mkdir(parent, { recursive: true });
    const stage = await mkdtemp(join(parent, '.siwc-'));
    try {
        const kept = [...files].flatMap(([path, content]) => {
            const target = path.startsWith('packages/local/src/')
                ? path.slice('packages/local/'.length)
                : path === 'LICENSE' || path === 'THIRD_PARTY_NOTICES.md'
                  ? path
                  : null;
            return target && !target.split('/').includes('..') ? [{ target, content }] : [];
        });
        await Promise.all(
            kept.map(async ({ target, content }) => {
                await mkdir(dirname(join(stage, target)), { recursive: true });
                await writeFile(join(stage, target), content);
            }),
        );
        await writeFile(
            join(stage, 'package.json'),
            JSON.stringify({
                private: true,
                type: 'module',
                dependencies: { ...dependencies, '@napi-rs/keyring': '2.1.2' },
                devDependencies: { esbuild: '0.28.0' },
            }),
        );
        installDependencies(stage);
        run(
            'Build the ChatGPT DevKit',
            process.execPath,
            [
                join('node_modules', 'esbuild', 'bin', 'esbuild'),
                'src/index.ts',
                '--bundle',
                '--platform=node',
                '--format=esm',
                '--packages=external',
                '--outfile=sdk.mjs',
            ],
            stage,
        );
        await rm(destination, { recursive: true, force: true });
        await rename(stage, destination);
    } finally {
        await rm(stage, { recursive: true, force: true });
    }
}
