import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { readAudioDuration, bufferSource } from '../src/media/audio-duration.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const fixtureDir = fileURLToPath(new URL('./fixtures/audio', import.meta.url));
const durasiNative = (buf) => native.audioDuration(buf) ?? undefined;

test('audioDuration native sama dengan JS untuk semua fixture audio', { skip: !native }, async () => {
    const files = readdirSync(fixtureDir);
    assert.ok(files.length >= 5);
    for (const name of files) {
        const buf = readFileSync(join(fixtureDir, name));
        const js = await readAudioDuration(bufferSource(buf));
        assert.equal(durasiNative(buf), js, name);
    }
});

test('fuzz 300 buffer acak: audioDuration native sama-sama undefined', { skip: !native }, async () => {
    let seed = 20261219;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    for (let i = 0; i < 300; i++) {
        const len = Math.floor(rng() * 300);
        const buf = Buffer.alloc(len);
        for (let j = 0; j < len; j++) {
            buf[j] = Math.floor(rng() * 256);
        }
        const js = await readAudioDuration(bufferSource(buf));
        assert.equal(durasiNative(buf), js, buf.toString('hex'));
    }
});
