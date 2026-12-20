import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { matchVoiceWakePhrase, removeVoiceWakePhrase } from '../src/media/voice.js';
import { normalizeVoiceTextJs } from '../src/media/voice-text.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const SAMPLES = [
    '  Halo, DUNIA!! café  ', 'ÉLANA Bot', 'hey\u00a0bot\ttulis', '日本語のテスト', 'emoji 🎉 test',
    '', '   ', '!!!', 'Straße', 'ÆON', 'ﬁle'
];

test('normalizeVoiceText native setara JS', { skip: !native }, () => {
    for (const entry of SAMPLES) {
        assert.equal(native.normalizeVoiceText(entry), normalizeVoiceTextJs(entry), entry);
    }
});

test('matchVoiceWakePhrase native setara JS', { skip: !native }, () => {
    const phrases = ['hey', 'Hey Bot', 'hé bot', 'hey bot!', 'halo dunia'];
    for (const entry of SAMPLES) {
        assert.deepEqual(native.matchVoiceWakePhrase(entry, phrases) ?? null, matchVoiceWakePhrase(entry, phrases));
    }
    assert.equal(native.removeVoiceWakePhrase('Hey Bot play music', 'hey bot'), removeVoiceWakePhrase('Hey Bot play music', 'hey bot'));
    assert.equal(native.removeVoiceWakePhrase('play music', ''), removeVoiceWakePhrase('play music', ''));
});

test('fuzz 400 string acak: voice text native sama dengan JS', { skip: !native }, () => {
    let seed = 20261222;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const pool = 'aAzZ09 éÉüÜñÑßøØabc -,._!?@#\t\u00a0日本語の🎉чя\u0301\u0308';
    const poolChars = [...pool];
    const randomText = () => {
        const length = Math.floor(rng() * 24);
        return Array.from({ length }, () => poolChars[Math.floor(rng() * poolChars.length)]).join('');
    };
    for (let i = 0; i < 400; i++) {
        const text = randomText();
        assert.equal(native.normalizeVoiceText(text), normalizeVoiceTextJs(text), JSON.stringify(text));
        const phrase = randomText();
        assert.equal(native.removeVoiceWakePhrase(text, phrase), removeVoiceWakePhrase(text, phrase), `${JSON.stringify(text)} / ${JSON.stringify(phrase)}`);
        const phrases = [randomText(), randomText(), 'hey bot'];
        assert.deepEqual(
            native.matchVoiceWakePhrase(text, phrases) ?? null,
            matchVoiceWakePhrase(text, phrases),
            JSON.stringify(text)
        );
    }
});
