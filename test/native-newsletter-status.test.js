import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import {
    buildNewsletterStatusNode,
    buildNewsletterStatusReactionNode,
    buildNewsletterStatusRevokeNode,
    parseNewsletterStatusAck,
    parseNewsletterStatusesResponse,
    parseNewsletterStatusUpdatesResponse,
    toNewsletterServerId
} from '../src/newsletter/status.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const norm = value => {
    if (value === undefined) return undefined;
    if (Buffer.isBuffer(value) || value instanceof Uint8Array) return Array.from(value);
    if (Array.isArray(value)) return value.map(norm);
    if (value && typeof value === 'object') {
        const out = {};
        for (const [key, item] of Object.entries(value)) {
            if (item !== undefined) out[key] = norm(item);
        }
        return out;
    }
    return value;
};

const strip = (value, keys) => {
    const copy = { ...value };
    for (const key of keys) delete copy[key];
    return copy;
};

const nativeBuildStatus = options => {
    const { payload, ...rest } = options;
    return native.buildNewsletterStatusNode(rest, payload);
};

const outcome = fn => {
    try {
        return { value: norm(fn()) };
    }
    catch (error) {
        return { error: error.message };
    }
};

const compare = (label, jsFn, nativeFn) => {
    const expected = outcome(jsFn);
    const actual = outcome(nativeFn);
    assert.deepEqual(actual, expected, label);
};

test('newsletter status native: contoh tetap', { skip: !native }, () => {
    for (const value of [99, '123', ' 123 ', 'abc', 98, 2147476648, 1.5, '0x10']) {
        compare(`server id ${JSON.stringify(value)}`, () => toNewsletterServerId(value), () => native.toNewsletterServerId(value));
    }
    compare('label', () => toNewsletterServerId('abc', 'before'), () => native.toNewsletterServerId('abc', 'before'));

    const ack = { tag: 'ack', attrs: { class: 'status', id: 'ABC', from: '1@newsletter', t: '1700', server_id: '123', edit: '7', application_error: '400', backoff: '5' } };
    compare('ack', () => strip(parseNewsletterStatusAck(ack, { jid: '1@newsletter', messageId: 'ABC' }), ['node']), () => native.parseNewsletterStatusAck(ack, '1@newsletter', 'ABC'));
    for (const [node, jid, messageId] of [
        [ack, '2@newsletter', 'ABC'],
        [ack, '1@newsletter', 'XYZ'],
        [{ tag: 'ack', attrs: { class: 'message' } }, undefined, undefined],
        [{ tag: 'iq', attrs: {} }, undefined, undefined],
        [{ tag: 'ack', attrs: {} }, undefined, undefined]
    ]) {
        compare('ack invalid', () => strip(parseNewsletterStatusAck(node, { jid, messageId }), ['node']), () => native.parseNewsletterStatusAck(node, jid, messageId));
    }

    const base = { jid: '1203630@newsletter', payload: Buffer.from([1, 2, 3]), messageId: '3EB0X' };
    compare('status text', () => buildNewsletterStatusNode(base), () => nativeBuildStatus(base));
    compare('status media', () => buildNewsletterStatusNode({ ...base, mediaType: 'image', mediaHandle: '999' }), () => nativeBuildStatus({ ...base, mediaType: 'image', mediaHandle: '999' }));
    compare('status question', () => buildNewsletterStatusNode({ ...base, mediaType: 'video', mediaId: 12, interactionType: 'question', aiContent: true }), () => nativeBuildStatus({ ...base, mediaType: 'video', mediaId: 12, interactionType: 'question', aiContent: true }));
    compare('status reshare', () => buildNewsletterStatusNode({ ...base, mediaType: 'image', mediaHandle: '1', interactionType: 'question_reshare', parentServerId: 123, responseServerId: 456 }), () => nativeBuildStatus({ ...base, mediaType: 'image', mediaHandle: '1', interactionType: 'question_reshare', parentServerId: 123, responseServerId: 456 }));
    compare('status response', () => buildNewsletterStatusNode({ ...base, interactionType: 'question_response', parentServerId: '100', responseServerId: 456 }), () => nativeBuildStatus({ ...base, interactionType: 'question_response', parentServerId: '100', responseServerId: 456 }));

    for (const options of [
        { ...base, jid: '1@s.whatsapp.net' },
        { ...base, messageId: '' },
        { ...base, payload: 'nope' },
        { ...base, mediaType: 'sticker' },
        { ...base, mediaId: '5' },
        { ...base, mediaType: 'image' },
        { ...base, interactionType: 'nope' },
        { ...base, interactionType: 'question_reshare' },
        { ...base, interactionType: 'question_response', mediaType: 'image', mediaHandle: '1' },
        { ...base, interactionType: 'question_response' }
    ]) {
        compare('status invalid', () => buildNewsletterStatusNode(options), () => nativeBuildStatus(options));
    }

    const reactionBase = { jid: '1203630@newsletter', messageId: '3EB0Y', parentServerId: 100 };
    compare('reaction', () => buildNewsletterStatusReactionNode({ ...reactionBase, reaction: '👍' }), () => native.buildNewsletterStatusReactionNode({ ...reactionBase, reaction: '👍' }));
    compare('reaction revoke', () => buildNewsletterStatusReactionNode(reactionBase), () => native.buildNewsletterStatusReactionNode(reactionBase));
    compare('reaction invalid', () => buildNewsletterStatusReactionNode({ jid: '1203630@newsletter', messageId: '3EB0Y' }), () => native.buildNewsletterStatusReactionNode({ jid: '1203630@newsletter', messageId: '3EB0Y' }));

    compare('revoke', () => buildNewsletterStatusRevokeNode({ jid: '1203630@newsletter', statusId: '999' }), () => native.buildNewsletterStatusRevokeNode({ jid: '1203630@newsletter', statusId: '999' }));
    compare('revoke invalid', () => buildNewsletterStatusRevokeNode({ jid: '1203630@newsletter' }), () => native.buildNewsletterStatusRevokeNode({ jid: '1203630@newsletter' }));

    const statusesNode = {
        tag: 'iq',
        attrs: {},
        content: [{
            tag: 'statuses',
            attrs: { jid: '1203630@newsletter', t: '42' },
            content: [{
                tag: 'status',
                attrs: { id: 'A', server_id: '123', t: '7', is_sender: 'true', type: 'text', edit: '8' },
                content: [
                    { tag: 'plaintext', attrs: { mediatype: 'image' } },
                    { tag: 'reaction', attrs: { code: '❤' } },
                    {
                        tag: 'meta',
                        attrs: { interaction_type: 'question', msg_edit_t: '11', original_msg_t: '10' },
                        content: [
                            { tag: 'ai_content', attrs: {} },
                            { tag: 'paid_partnership', attrs: {} },
                            {
                                tag: 'admin_profile',
                                attrs: { id: '1@newsletter' },
                                content: [
                                    { tag: 'name', attrs: {}, content: 'Admin' },
                                    { tag: 'picture', attrs: { id: 'P', direct_path: '/d' } }
                                ]
                            }
                        ]
                    },
                    { tag: 'reactions', attrs: {}, content: [{ tag: 'reaction', attrs: { code: '❤', count: '3' } }] },
                    { tag: 'views_count', attrs: { count: '9' } },
                    { tag: 'responses_count', attrs: { count: '2' } }
                ]
            }]
        }]
    };
    const parseStatuses = node => {
        const parsed = parseNewsletterStatusesResponse(node);
        return { ...parsed, statuses: parsed.statuses.map(status => strip(status, ['message', 'node'])) };
    };
    compare('statuses', () => parseStatuses(statusesNode), () => native.parseNewsletterStatusesResponse(statusesNode));
    compare('statuses missing', () => parseStatuses({ tag: 'iq', attrs: {}, content: [{ tag: 'x' }] }), () => native.parseNewsletterStatusesResponse({ tag: 'iq', attrs: {}, content: [{ tag: 'x' }] }));

    const updatesNode = { tag: 'iq', attrs: {}, content: [{ tag: 'status_updates', attrs: { jid: '1203630@newsletter' }, content: [{ tag: 'statuses', attrs: { jid: '1203630@newsletter', t: '1' }, content: [] }] }] };
    compare('updates', () => parseNewsletterStatusUpdatesResponse(updatesNode), () => native.parseNewsletterStatusUpdatesResponse(updatesNode));
    compare('updates missing', () => parseNewsletterStatusUpdatesResponse({ tag: 'iq', attrs: {}, content: [] }), () => native.parseNewsletterStatusUpdatesResponse({ tag: 'iq', attrs: {}, content: [] }));
});

test('fuzz 200 kombinasi acak: newsletter status native sama dengan JS', { skip: !native }, () => {
    let seed = 20261224;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const int = max => Math.floor(rng() * max);
    const pick = items => items[int(items.length)];
    const maybe = items => (rng() > 0.4 ? pick(items) : undefined);

    for (let i = 0; i < 200; i++) {
        const jid = pick(['1203630@newsletter', '1@s.whatsapp.net', '']);
        const options = {
            jid,
            payload: Buffer.from([int(256), int(256)]),
            messageId: pick(['3EB0X', '']),
            mediaType: maybe(['image', 'video', 'audio', 'gif', 'sticker']),
            mediaHandle: maybe(['123', 456]),
            mediaId: maybe(['9', 10]),
            parentServerId: maybe([100, 'abc', 98, 2147476648]),
            responseServerId: maybe([7, '8']),
            interactionType: maybe(['question', 'question_response', 'question_reshare', 'nope']),
            aiContent: rng() > 0.5
        };
        compare(`status fuzz ${i}`, () => buildNewsletterStatusNode(options), () => nativeBuildStatus(options));

        const reactionOptions = {
            jid,
            messageId: pick(['3EB0Y', '']),
            parentServerId: maybe([100, 'abc', 98]),
            reaction: maybe(['👍', '❤', ''])
        };
        compare(`reaction fuzz ${i}`, () => buildNewsletterStatusReactionNode(reactionOptions), () => native.buildNewsletterStatusReactionNode(reactionOptions));

        const ackNode = { tag: pick(['ack', 'iq']), attrs: { class: maybe(['status', 'message']), id: maybe(['A', 'B']), from: maybe(['1@newsletter', '2@newsletter']), t: maybe(['1', 'x', '']), server_id: maybe(['99', 'abc', '2147476647']), error: maybe(['', '401']) } };
        const ackJid = maybe(['1@newsletter', '2@newsletter']);
        const ackMessageId = maybe(['A', 'B']);
        compare(
            `ack fuzz ${i}`,
            () => strip(parseNewsletterStatusAck(ackNode, { jid: ackJid, messageId: ackMessageId }), ['node']),
            () => native.parseNewsletterStatusAck(ackNode, ackJid, ackMessageId)
        );

        const children = [];
        if (rng() > 0.5) children.push({ tag: 'plaintext', attrs: maybe([{ mediatype: 'image' }, {}]) });
        if (rng() > 0.5) children.push({ tag: 'reaction', attrs: maybe([{ code: '❤' }, {}]) });
        if (rng() > 0.5) children.push({ tag: 'meta', attrs: maybe([{ interaction_type: 'question', msg_edit_t: '5' }, {}]), content: rng() > 0.5 ? [{ tag: pick(['ai_content', 'paid_partnership']), attrs: {} }] : undefined });
        if (rng() > 0.5) children.push({ tag: 'reactions', attrs: {}, content: [{ tag: 'reaction', attrs: maybe([{ code: '❤', count: '2' }, {}]) }] });
        if (rng() > 0.5) children.push({ tag: 'views_count', attrs: maybe([{ count: '3' }, {}]) });
        const statusNode = {
            tag: 'iq',
            attrs: {},
            content: [{
                tag: 'statuses',
                attrs: { jid, t: maybe(['1', 'x']) },
                content: [{ tag: 'status', attrs: { id: maybe(['A']), server_id: maybe(['99', 'x']), is_sender: maybe(['true', 'false']), type: maybe(['text']) }, content: children }]
            }]
        };
        const parseStatuses = node => {
            const parsed = parseNewsletterStatusesResponse(node);
            return { ...parsed, statuses: parsed.statuses.map(status => strip(status, ['message', 'node'])) };
        };
        compare(`statuses fuzz ${i}`, () => parseStatuses(statusNode), () => native.parseNewsletterStatusesResponse(statusNode));
    }
});
