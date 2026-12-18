import assert from 'node:assert/strict';
import { test } from 'node:test';
import { encodeBinaryNode } from '../src/WABinary/encode.js';
import * as constants from '../src/WABinary/constants.js';

const JS_OPTS = { ...constants };
const jsEncode = (node) => encodeBinaryNode(node, JS_OPTS, [0]);

test('node kecil lewat bridge sama dengan jalur JS', () => {
    const nodes = [
        { tag: 'receipt', attrs: { id: '1' } },
        { tag: 'x', attrs: {}, content: [] },
        { tag: 'x', attrs: {}, content: '' },
        { tag: 'ping', attrs: {} },
        { tag: 'x' },
        { tag: 'x', content: 'tanpa attrs' },
        { tag: 'message', attrs: { to: '628111@s.whatsapp.net', type: 'text' }, content: 'hi' },
        { tag: 'a', attrs: { x: '1' }, content: [{ tag: 'b', attrs: { y: '2' }, content: [{ tag: 'c', attrs: {}, content: new Uint8Array([9, 9]) }] }] },
        { tag: 'enc', attrs: {}, content: Buffer.from([1, 2, 3]) },
        { tag: 'x', attrs: { a: null, b: undefined, c: 'ok' }, content: [] }
    ];
    for (const node of nodes) {
        assert.equal(encodeBinaryNode(node).equals(jsEncode(node)), true, JSON.stringify(node));
    }
});

test('fuzz 300 node acak: jalur bridge sama dengan jalur JS', () => {
    let seed = 1337;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const pilih = (arr) => arr[Math.floor(rng() * arr.length) % arr.length];
    const tags = ['message', 'receipt', 'enc', 'iq', 'success', 'notification', 'ack', 'presence', 'stream:error', 'chatstate'];
    const attrKeys = ['to', 'from', 'id', 'type', 'v', 't', 'category', 'name', 'participant'];
    const attrVals = ['628111@s.whatsapp.net', '3EB0ABCDEF', 'text', '2', 'true', '1234567890', ''];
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
            node.content = Uint8Array.from({ length: Math.floor(rng() * 40) }, () => Math.floor(rng() * 256));
        }
        return node;
    };
    for (let i = 0; i < 300; i++) {
        const node = buatNode(3);
        assert.equal(encodeBinaryNode(node).equals(jsEncode(node)), true, JSON.stringify(node));
    }
});

test('kasus tepi lewat bridge tetap sama dengan jalur JS (payload >= 96 byte)', () => {
    const isi = new Uint8Array(100).fill(1);
    const nodes = [
        { tag: 'x', attrs: { a: '' }, content: isi },
        { tag: 'x', attrs: { a: '628111_1:2@g.us' }, content: isi },
        { tag: 'x', attrs: { a: 'abc_def@g.us' }, content: isi },
        { tag: 'x', attrs: { a: 'abc_x:y@g.us' }, content: isi },
        { tag: 'x', attrs: {}, content: '628111_1:2@g.us' },
        { tag: 'x', content: isi },
        { tag: 'x', attrs: { a: null, b: undefined }, content: isi },
        { tag: 'x', content: [{ tag: 'y', content: isi }] }
    ];
    for (const node of nodes) {
        assert.equal(encodeBinaryNode(node).equals(jsEncode(node)), true, JSON.stringify(node.attrs ?? null));
    }
});

test('node tanpa attrs >= 96 byte dikodekan lewat bridge seperti jalur JS', () => {
    const node = { tag: 'x', content: new Uint8Array(200).fill(2) };
    assert.equal(encodeBinaryNode(node).equals(jsEncode(node)), true);
});

test('tag kosong dan tipe salah tetap melempar error yang sama', () => {
    for (const node of [{ tag: '', attrs: {} }, { tag: 123, attrs: {} }]) {
        assert.throws(() => jsEncode(node));
        assert.throws(() => encodeBinaryNode(node), e => e.message === (() => { try { jsEncode(node); } catch (err) { return err.message; } })());
    }
});
