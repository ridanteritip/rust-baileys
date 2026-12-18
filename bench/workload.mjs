import { performance } from 'node:perf_hooks';
import { encodeBinaryNode } from '../src/WABinary/encode.js';
import { decodeBinaryNode } from '../src/WABinary/decode.js';
import { getContentType, normalizeMessageContent } from '../src/messages/build.js';
import { proto } from '../WAProto/index.js';

const messageProto = proto.Message.create({
    conversation: 'halo apa kabar '.repeat(8),
    messageContextInfo: { deviceListMetadataVersion: 2 },
    extendedTextMessage: {
        text: 'halo apa kabar '.repeat(8),
        contextInfo: {
            stanzaId: '3EB0ABCDEF1234',
            participant: '628111222333@s.whatsapp.net',
            quotedMessage: { conversation: 'quoted text here' }
        }
    }
});
const protoBytes = proto.Message.encode(messageProto).finish();

const messageNode = {
    tag: 'message',
    attrs: {
        to: '628111222333@s.whatsapp.net',
        from: '628222333444@s.whatsapp.net',
        id: '3EB0ABCDEF1234',
        type: 'text',
        t: '1720000000',
        category: 'peer',
        notify: 'Kontak'
    },
    content: [{ tag: 'enc', attrs: { v: '2', type: 'msg' }, content: protoBytes }]
};
const stanza = encodeBinaryNode(messageNode);

const N = 3000;
let t = performance.now();
for (let i = 0; i < N; i++) await decodeBinaryNode(stanza);
console.log(`decodeBinaryNode   ${(((performance.now() - t) / N) * 1000).toFixed(2)} us/op`);

const decodedNode = await decodeBinaryNode(stanza);
const encChild = decodedNode.content.find(c => c.tag === 'enc');
t = performance.now();
for (let i = 0; i < N; i++) proto.Message.decode(encChild.content);
console.log(`proto.Message.decode ${(((performance.now() - t) / N) * 1000).toFixed(2)} us/op`);

const decodedMsg = proto.Message.decode(protoBytes);
t = performance.now();
for (let i = 0; i < N; i++) {
    normalizeMessageContent(decodedMsg);
    getContentType(decodedMsg);
}
console.log(`normalize+getContentType ${(((performance.now() - t) / N) * 1000).toFixed(2)} us/op`);

t = performance.now();
for (let i = 0; i < N; i++) {
    proto.Message.encode(messageProto).finish();
    encodeBinaryNode(messageNode);
}
console.log(`proto.encode+encodeBinaryNode ${(((performance.now() - t) / N) * 1000).toFixed(2)} us/op`);
