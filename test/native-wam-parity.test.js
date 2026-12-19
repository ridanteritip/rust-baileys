import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { encodeWAM } from '../src/WAM/encode.js';
import { WEB_EVENTS, WEB_GLOBALS } from '../src/WAM/constants.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const NUMBER_POOL = [0, 1, 2, 7, 127, -1, -128, 128, 300, -300, 32767, 32768, -40000, 70000, 2147483647, -2147483648, 3000000000, 1.5, -2.25];
const STRING_POOL = ['', 'a', 'abc', 'héllo', 'x'.repeat(200), 'y'.repeat(600)];

const buatNilai = (type, rng) => {
    if (type === 'boolean') return rng() < 0.5;
    if (type === 'string' || type === undefined) return STRING_POOL[Math.floor(rng() * STRING_POOL.length)];
    if (typeof type === 'object') {
        const values = Object.values(type);
        return values[Math.floor(rng() * values.length)];
    }
    return NUMBER_POOL[Math.floor(rng() * NUMBER_POOL.length)];
};

test('encodeWam native setara JS untuk contoh tetap', { skip: !native }, () => {
    const info = {
        protocolVersion: 5,
        sequence: 123,
        events: [
            { WamDroppedEvent: { props: { droppedEventCode: 1, droppedEventCount: 42, isFromWamsys: false }, globals: { abKey2: 'abc', appBuild: 2 } } },
            { MetaVerifiedInteraction: { props: { businessOwnerJid: '628111@s.whatsapp.net', businessOwnerPlatform: 2, metaVerifiedInteractionAction: 4 }, globals: {} } },
            { SomeMadeUpEvent: { props: {}, globals: {} } }
        ].slice(0, 2)
    };
    const js = encodeWAM(structuredClone(info));
    const rs = native.encodeWam(info);
    assert.equal(Buffer.from(rs).equals(js), true);
});

test('fuzz 300 binaryInfo acak: encodeWam native sama dengan JS', { skip: !native }, () => {
    let seed = 20261220;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const pick = (arr) => arr[Math.floor(rng() * arr.length) % arr.length];
    for (let i = 0; i < 300; i++) {
        const events = [];
        const jumlahEvent = 1 + Math.floor(rng() * 3);
        for (let e = 0; e < jumlahEvent; e++) {
            const def = pick(WEB_EVENTS);
            const props = {};
            const entries = Object.entries(def.props);
            const mulai = Math.floor(rng() * entries.length) % entries.length;
            const jumlahProp = Math.floor(rng() * Math.min(3, entries.length));
            for (let p = 0; p < jumlahProp; p++) {
                const [name, spec] = entries[(mulai + p) % entries.length];
                props[name] = buatNilai(spec[1], rng);
            }
            const globals = {};
            const jumlahGlobal = Math.floor(rng() * 2);
            for (let g = 0; g < jumlahGlobal; g++) {
                const defGlobal = pick(WEB_GLOBALS);
                globals[defGlobal.name] = buatNilai(defGlobal.type, rng);
            }
            events.push({ [def.name]: { props, globals } });
        }
        const info = { protocolVersion: 5, sequence: Math.floor(rng() * 65536), events };
        const js = encodeWAM(structuredClone(info));
        const rs = native.encodeWam(info);
        assert.equal(Buffer.from(rs).equals(js), true, JSON.stringify(info).slice(0, 400));
    }
});
