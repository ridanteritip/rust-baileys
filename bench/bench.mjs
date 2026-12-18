import { performance } from 'node:perf_hooks';
import { encodeBinaryNode } from '../src/WABinary/encode.js';
import { decodeBinaryNode } from '../src/WABinary/decode.js';
import * as constants from '../src/WABinary/constants.js';
import { jidDecode, jidNormalizedUser } from '../src/WABinary/jid-utils.js';
import { proto } from '../WAProto/index.js';

const JS_ENCODE_OPTS = { ...constants };

const makeNode = (size) => ({
    tag: 'message',
    attrs: { to: '120363000000000000@g.us', id: '3EB0BENCH', type: 'text' },
    content: [{ tag: 'enc', attrs: { v: '2', type: 'msg' }, content: new Uint8Array(size).fill(7) }]
});

const cases = [];

const bench = (name, fn, iterations) => cases.push({ name, fn, iterations });

for (const size of [40, 100, 300, 4000, 30000]) {
    const node = makeNode(size);
    const buffer = encodeBinaryNode(node);
    const n = size >= 30000 ? 500 : size < 300 ? 5000 : 2000;
    bench(`encode default ${size}B`, () => encodeBinaryNode(node), n);
    bench(`encode js ${size}B`, () => encodeBinaryNode(node, JS_ENCODE_OPTS, [0]), n);
    bench(`decode ${buffer.length}B`, async () => decodeBinaryNode(buffer), n);
}

bench('jidNormalizedUser', () => {
    for (let i = 0; i < 1000; i++) jidNormalizedUser(`628111${i}:5@s.whatsapp.net`);
}, 200);

bench('jidDecode', () => {
    for (let i = 0; i < 1000; i++) jidDecode(`628111${i}_3:2@c.us`);
}, 200);

const protoBuffer = proto.Message.encode(proto.Message.create({
    conversation: 'hello world '.repeat(20),
    extendedTextMessage: {
        text: 'hi',
        contextInfo: {
            stanzaId: '3EB0X',
            participant: '62811@s.whatsapp.net',
            quotedMessage: { conversation: 'quoted text' }
        }
    }
})).finish();
bench('proto Message decode', () => proto.Message.decode(protoBuffer), 3000);
bench('proto Message encode', () => proto.Message.encode(proto.Message.decode(protoBuffer)).finish(), 3000);

const results = [];
for (const { name, fn, iterations } of cases) {
    await fn();
    const start = performance.now();
    for (let i = 0; i < iterations; i++) await fn();
    const ms = performance.now() - start;
    results.push({ name, iterations, ms, usPerOp: (ms / iterations) * 1000 });
}

const width = Math.max(...results.map(r => r.name.length));
for (const r of results) {
    console.log(`${r.name.padEnd(width)}  ${r.usPerOp.toFixed(2).padStart(9)} us/op  (${r.iterations} iter, ${r.ms.toFixed(1)} ms)`);
}
