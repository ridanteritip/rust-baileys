import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import {
    binaryNodeToString,
    getBinaryNodeChildString,
    getBinaryNodeChildUInt,
    reduceBinaryNodeToDictionary
} from '../src/WABinary/generic-utils.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

// JSON-ifikasi: Buffer → array angka (untuk serde_json di sisi Rust).
const toJson = (node) => {
    if (!node) return node;
    const content = node.content;
    let jsonContent = content;
    if (Buffer.isBuffer(content)) jsonContent = Array.from(content);
    else if (Array.isArray(content)) jsonContent = content.map(toJson);
    return { tag: node.tag, attrs: node.attrs, content: jsonContent };
};

const node = (tag, attrs, content) => ({ tag, attrs, content });

test('node utils native: contoh tetap', { skip: !native }, () => {
    const root = node('iq', { id: '1' }, [
        node('query', { xmlns: 'w:sync' }, [node('count', {}, Buffer.from([1, 2])), node('s', {}, 'hello')]),
        node('error', { code: '401', text: 'nope' })
    ]);
    const json = toJson(root);
    assert.equal(native.binaryNodeToString(json), binaryNodeToString(root));
    assert.equal(native.binaryNodeToString(json, 1), binaryNodeToString(root, 1));
    const query = root.content[0];
    assert.equal(native.getBinaryNodeChildString(toJson(query), 's'), getBinaryNodeChildString(query, 's'));
    assert.equal(native.getBinaryNodeChildUint(toJson(query), 'count', 2), getBinaryNodeChildUInt(query, 'count', 2));
    assert.equal(native.getBinaryNodeChildString(toJson(query), 'nope') ?? undefined, getBinaryNodeChildString(query, 'nope'));

    const props = node('props', {}, [
        node('prop', { name: 'a', value: '1' }),
        node('prop', { name: 'b', config_value: '2' }),
        node('prop', { config_code: '999', value: '3' }),
        node('prop', { name: 'a', value: '4' })
    ]);
    assert.deepEqual(
        native.reduceBinaryNodeToDictionary(toJson(props), 'prop'),
        reduceBinaryNodeToDictionary(props, 'prop')
    );
});

test('fuzz 300 pohon node acak: node utils native sama dengan JS', { skip: !native }, () => {
    let seed = 20261223;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const pick = (arr) => arr[Math.floor(rng() * arr.length) % arr.length];
    const tags = ['iq', 'query', 'count', 's', 'prop', 'error', 'message', 'enc', 'ping'];
    const keys = ['id', 'type', 'name', 'value', 'config_value', 'config_code', 'text', 'code', 'xmlns'];
    const makeNode = (depth) => {
        const attrs = {};
        const attrCount = Math.floor(rng() * 4);
        for (let i = 0; i < attrCount; i++) attrs[pick(keys)] = pick(['1', '2', 'abc', '', 'w:sync', '401']);
        const roll = rng();
        let content;
        if (depth > 0 && roll < 0.45) {
            content = Array.from({ length: Math.floor(rng() * 3) }, () => makeNode(depth - 1));
        }
        else if (roll < 0.65) content = Buffer.from(Array.from({ length: 1 + Math.floor(rng() * 5) }, () => Math.floor(rng() * 256)));
        else if (roll < 0.8) content = pick(['hello', 'привет', '']);
        return node(pick(tags), attrs, content);
    };
    for (let i = 0; i < 300; i++) {
        const root = makeNode(3);
        const json = toJson(root);
        assert.equal(native.binaryNodeToString(json), binaryNodeToString(root), JSON.stringify(json).slice(0, 300));
        assert.equal(native.binaryNodeToString(json, 2), binaryNodeToString(root, 2));
        const childTag = pick(['query', 'count', 's', 'prop', 'nope']);
        assert.equal(native.getBinaryNodeChildString(json, childTag) ?? undefined, getBinaryNodeChildString(root, childTag));
        const length = Math.floor(rng() * 5);
        const jsUint = getBinaryNodeChildUInt(root, childTag, length);
        const rsUint = native.getBinaryNodeChildUint(json, childTag, length) ?? undefined;
        assert.equal(Number.isNaN(jsUint) ? 'nan' : jsUint, Number.isNaN(rsUint) ? 'nan' : rsUint);
        const dictTag = pick(['query', 'prop', 's', 'error']);
        const jsDict = Object.fromEntries(Object.entries(reduceBinaryNodeToDictionary(root, dictTag)).filter(([, value]) => value !== undefined));
        const rsDict = Object.fromEntries(Object.entries(native.reduceBinaryNodeToDictionary(json, dictTag)).filter(([, value]) => value !== null));
        assert.deepEqual(rsDict, jsDict);
    }
});
