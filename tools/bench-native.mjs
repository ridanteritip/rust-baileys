import { createRequire } from 'node:module';
import { performance } from 'node:perf_hooks';
import * as constants from '../src/WABinary/constants.js';
import { decodeDecompressedBinaryNode } from '../src/WABinary/decode.js';
import { encodeBinaryNode } from '../src/WABinary/encode.js';
import { binaryNodeToString, getBinaryNodeChild } from '../src/WABinary/generic-utils.js';
import { bytesToCrockford, encodeBigEndian, getKeyAuthor } from '../src/internal/generics.js';
import { normalizeVoiceText } from '../src/media/voice.js';
import { jidNormalizedUser } from '../src/WABinary/jid-utils.js';

const require = createRequire(import.meta.url);
const native = require('../native/baileys-node.node');

const node = {
    tag: 'message',
    attrs: { to: '628111@s.whatsapp.net', id: '3EB0A1B2C3D4E5', type: 'text' },
    content: [{ tag: 'enc', attrs: { v: '2', type: 'msg' }, content: Buffer.from(Array.from({ length: 64 }, (_, i) => i)) }]
};
const encoded = encodeBinaryNode(node).subarray(1);
const key = { fromMe: false, participantAlt: '', remoteJidAlt: 'alt@s.whatsapp.net', remoteJid: 'r@s.whatsapp.net' };
const crockford = Buffer.from([1, 2, 3, 4, 5, 6, 7, 8]);

const bench = (label, iterations, jsFn, nativeFn) => {
    for (let i = 0; i < Math.min(iterations, 5000); i++) {
        jsFn();
        nativeFn();
    }
    let start = performance.now();
    for (let i = 0; i < iterations; i++) jsFn();
    const jsMs = performance.now() - start;
    start = performance.now();
    for (let i = 0; i < iterations; i++) nativeFn();
    const nativeMs = performance.now() - start;
    console.log(`${label}: js ${jsMs.toFixed(1)}ms | native ${nativeMs.toFixed(1)}ms | ${(jsMs / nativeMs).toFixed(2)}x`);
};

bench('encodeBinaryNode', 50000, () => encodeBinaryNode(node), () => native.encodeBinaryNode(node));
bench('decodeBinaryNode', 50000, () => decodeDecompressedBinaryNode(encoded, { ...constants }), () => native.decodeBinaryNode(encoded));
const jsonNode = { tag: 'message', attrs: { to: '628111@s.whatsapp.net', id: '3EB0A1B2C3D4E5', type: 'text' }, content: [{ tag: 'enc', attrs: { v: '2', type: 'msg' }, content: [1, 2, 3, 4] }] };
bench('getBinaryNodeChildString', 200000, () => getBinaryNodeChild(jsonNode, 'enc'), () => native.getBinaryNodeChildString(jsonNode, 'enc'));
bench('binaryNodeToString', 100000, () => binaryNodeToString(jsonNode), () => native.binaryNodeToString(jsonNode));
bench('bytesToCrockford', 100000, () => bytesToCrockford(crockford), () => native.bytesToCrockford(crockford));
bench('encodeBigEndian', 200000, () => encodeBigEndian(123456, 4), () => native.encodeBigEndian(123456, 4));
bench('getKeyAuthor', 200000, () => getKeyAuthor(key, 'me'), () => native.getKeyAuthor(key, 'me'));
bench('normalizeVoiceText', 50000, () => normalizeVoiceText('Héllo,  dunia! Ini suara saya...'), () => native.normalizeVoiceText('Héllo,  dunia! Ini suara saya...'));
bench('jidNormalizedUser', 200000, () => jidNormalizedUser('628111:12@s.whatsapp.net'), () => native.jidNormalizedUser('628111:12@s.whatsapp.net'));
