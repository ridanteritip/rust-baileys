import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import {
    bytesToCrockford,
    encodeBigEndian,
    getCallStatusFromNode,
    getCodeFromWSError,
    getErrorCodeFromStreamError,
    getKeyAuthor,
    getStatusFromReceiptType,
    isStringNullOrEmpty,
    isWABusinessPlatform,
    unixTimestampSeconds,
    unpadRandomMax16
} from '../src/internal/generics.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const errorMessage = fn => {
    try {
        fn();
        return undefined;
    }
    catch (error) {
        return error.message;
    }
};

test('internal generics native: contoh tetap', { skip: !native }, () => {
    const keys = [
        { fromMe: true, remoteJid: 'x@s.whatsapp.net' },
        { fromMe: false, participantAlt: '', remoteJidAlt: 'alt@s.whatsapp.net', participant: 'p@s.whatsapp.net' },
        { remoteJid: 'r@s.whatsapp.net' },
        {}
    ];
    for (const key of keys) assert.equal(native.getKeyAuthor(key, 'me'), getKeyAuthor(key, 'me'));

    for (const value of [null, '', 'x', 0, false, []]) {
        assert.equal(native.isStringNullOrEmpty(value), isStringNullOrEmpty(value));
    }

    for (const buffer of [Buffer.from([1, 2, 3, 3, 3]), Buffer.from([9]), Buffer.alloc(0)]) {
        assert.equal(
            errorMessage(() => native.unpadRandomMax16(buffer)),
            errorMessage(() => unpadRandomMax16(buffer))
        );
    }
    assert.deepEqual(Array.from(native.unpadRandomMax16(Buffer.from([1, 2, 3, 3, 3]))), Array.from(unpadRandomMax16(Buffer.from([1, 2, 3, 3, 3]))));

    for (const [value, length] of [[0x01020304, 4], [1, 2], [0, 0], [-1, 4], [4294967296 + 5, 4]]) {
        assert.deepEqual(Array.from(native.encodeBigEndian(value, length)), Array.from(encodeBigEndian(value, length)));
    }

    for (const ms of [0, 1_700_000_000_500, -1500, 86399999]) {
        assert.equal(native.unixTimestampSeconds(ms), unixTimestampSeconds(new Date(ms)));
    }

    for (const type of [undefined, 'sender', 'played', 'read', 'read-self', 'nope']) {
        assert.equal(native.getStatusFromReceiptType(type) ?? null, getStatusFromReceiptType(type) ?? null);
    }

    for (const node of [{ tag: 'offer' }, { tag: 'terminate', attrs: { reason: 'timeout' } }, { tag: 'terminate', attrs: {} }, { tag: 'weird' }]) {
        assert.equal(native.getCallStatusFromNode(node), getCallStatusFromNode(node));
    }

    for (const error of [
        { message: 'Unexpected server response: 503' },
        { message: 'Unexpected server response: 200' },
        { message: 'boom', code: 'ECONNRESET' },
        { message: 'request timed out' },
        { message: 'boom' }
    ]) {
        assert.equal(native.getCodeFromWsError(error), getCodeFromWSError(error));
    }

    for (const platform of ['smbi', 'smba', 'smb', '']) {
        assert.equal(native.isWaBusinessPlatform(platform), isWABusinessPlatform(platform));
    }

    for (const buffer of [Buffer.alloc(0), Buffer.from([0]), Buffer.from([255]), Buffer.from([1, 2, 3, 4, 5])]) {
        assert.equal(native.bytesToCrockford(buffer), bytesToCrockford(buffer));
    }

    const streamErrors = [
        { tag: 'stream:error', attrs: {}, content: [{ tag: 'conflict' }] },
        { tag: 'stream:error', attrs: { code: '515' }, content: [] },
        { tag: 'stream:error', attrs: { code: '428' }, content: [{ tag: 'x' }] },
        { tag: 'stream:error', attrs: {}, content: [{ tag: 'unknown-tag' }] },
        { tag: 'stream:error', attrs: {} }
    ];
    for (const node of streamErrors) {
        const expected = getErrorCodeFromStreamError(node);
        const actual = native.getErrorCodeFromStreamError(node);
        assert.equal(actual.reason, expected.reason);
        assert.equal(actual.statusCode, expected.statusCode);
    }
});

test('fuzz 300 nilai acak: internal generics native sama dengan JS', { skip: !native }, () => {
    let seed = 20261223;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const int = max => Math.floor(rng() * max);
    const pick = items => items[int(items.length)];
    const randomBytes = max => Buffer.from(Array.from({ length: int(max) }, () => int(256)));
    const randomString = () => pick(['', 'x', 'read', 'sender', 'conflict', 'EABORT', 'timed out', 'Unexpected server response: 502', ' 515 ']);
    const randomKey = () => {
        const key = {};
        key.fromMe = rng() > 0.5;
        for (const field of ['participantAlt', 'remoteJidAlt', 'participant', 'remoteJid']) {
            if (int(3) === 0) key[field] = pick(['', 'a@s.whatsapp.net', 'b']);
        }
        return key;
    };

    for (let i = 0; i < 300; i++) {
        const key = randomKey();
        assert.equal(native.getKeyAuthor(key, 'me'), getKeyAuthor(key, 'me'), JSON.stringify(key));

        const length = int(20);
        const pad = int(17) + 1;
        const buffer = length === 0 ? Buffer.alloc(0) : Buffer.concat([randomBytes(length), Buffer.from([pad])]);
        assert.equal(
            errorMessage(() => native.unpadRandomMax16(buffer)),
            errorMessage(() => unpadRandomMax16(buffer))
        );

        const value = (rng() - 0.5) * 1e10;
        const width = int(8);
        assert.deepEqual(Array.from(native.encodeBigEndian(value, width)), Array.from(encodeBigEndian(value, width)));

        const ms = (rng() - 0.3) * 1e12;
        assert.equal(native.unixTimestampSeconds(ms), unixTimestampSeconds(new Date(ms)));

        const receipt = pick([undefined, 'sender', 'played', 'read', 'read-self', 'nope']);
        assert.equal(native.getStatusFromReceiptType(receipt) ?? null, getStatusFromReceiptType(receipt) ?? null);

        const callNode = { tag: pick(['offer', 'offer_notice', 'terminate', 'preaccept', 'transport', 'relaylatency', 'reject', 'accept', 'x']), attrs: { reason: pick([undefined, 'timeout', 'busy']) } };
        assert.equal(native.getCallStatusFromNode(callNode), getCallStatusFromNode(callNode));

        const wsError = { message: pick([undefined, randomString()]), code: pick([undefined, 'ECONNRESET', 'X']) };
        assert.equal(native.getCodeFromWsError(wsError), getCodeFromWSError(wsError));

        const buffer2 = randomBytes(10);
        assert.equal(native.bytesToCrockford(buffer2), bytesToCrockford(buffer2));

        const streamError = {
            tag: 'stream:error',
            attrs: pick([{}, { code: '' }, { code: '500' }, { code: 'abc' }, { code: '515' }, { code: '428' }]),
            content: pick([undefined, [], [{ tag: pick(['conflict', 'x', 'unknown']) }]])
        };
        const expected = getErrorCodeFromStreamError(streamError);
        const actual = native.getErrorCodeFromStreamError(streamError);
        assert.equal(actual.reason, expected.reason);
        if (Number.isNaN(expected.statusCode)) assert.equal(actual.statusCode, null);
        else assert.equal(actual.statusCode, expected.statusCode);
    }
});
