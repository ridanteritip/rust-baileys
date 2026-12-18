import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { encodeBinaryNode } from '../src/WABinary/encode.js';
import * as constants from '../src/WABinary/constants.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const JS_OPTS = { ...constants };
const jsEncode = (node) => encodeBinaryNode(node, JS_OPTS, [0]);

test('native encodeBinaryNode setara jalur JS untuk contoh tetap', { skip: !native }, () => {
    const nodes = [
        { tag: 'message', attrs: { to: '628111@s.whatsapp.net', id: '3EB0X', type: 'text' }, content: [{ tag: 'enc', attrs: { v: '2', type: 'msg' }, content: Buffer.from([1, 2, 3]) }] },
        { tag: 'receipt', attrs: { id: '1' } },
        { tag: 'x', attrs: {}, content: '' },
        { tag: 'x', attrs: { a: '' } },
        { tag: 'x', attrs: { a: '628111:5@s.whatsapp.net', b: 'abc_1:2@g.us' }, content: 'hi' },
        { tag: 'x', attrs: { a: 'DEADBEEF', b: '628111-5', c: '628111.5' } },
        { tag: 'x', attrs: { a: 'success', b: 'xmlstreamstart' }, content: [{ tag: 'y', attrs: { z: '1' } }] },
        { tag: 'x', attrs: {}, content: new Uint8Array(300).fill(9) }
    ];
    for (const node of nodes) {
        assert.equal(native.encodeBinaryNode(node).equals(jsEncode(node)), true, JSON.stringify(node));
    }
});

test('fuzz 400 node acak: native encodeBinaryNode sama dengan jalur JS', { skip: !native }, () => {
    let seed = 20261219;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const pilih = (arr) => arr[Math.floor(rng() * arr.length) % arr.length];
    const tags = ['message', 'receipt', 'enc', 'iq', 'success', 'notification', 'ack', 'presence', 'stream:error', 'chatstate'];
    const attrKeys = ['to', 'from', 'id', 'type', 'v', 't', 'category', 'name', 'participant'];
    const attrVals = [
        '628111@s.whatsapp.net', '3EB0ABCDEF', 'text', '2', 'true', '1234567890', '',
        '628111:5@s.whatsapp.net', '628111_1:2@g.us', 'abc_def@g.us', '0@lid', 'x@hosted',
        'success', 'error', 'DEADBEEF', '628111-5', '628111.5', 'é漢'
    ];
    const buatNode = (depth) => {
        const attrs = {};
        const n = Math.floor(rng() * 4);
        for (let i = 0; i < n; i++) {
            attrs[pilih(attrKeys)] = pilih(attrVals);
        }
        const node = { tag: pilih(tags), attrs };
        const c = rng();
        if (depth > 0 && c < 0.4) {
            node.content = Array.from({ length: Math.floor(rng() * 3) }, () => buatNode(depth - 1));
        }
        else if (c < 0.6) {
            node.content = pilih(attrVals);
        }
        else if (c < 0.75) {
            node.content = Uint8Array.from({ length: Math.floor(rng() * 60) }, () => Math.floor(rng() * 256));
        }
        return node;
    };
    for (let i = 0; i < 400; i++) {
        const node = buatNode(3);
        assert.equal(native.encodeBinaryNode(node).equals(jsEncode(node)), true, JSON.stringify(node));
    }
});
