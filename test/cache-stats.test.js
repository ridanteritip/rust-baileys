// Hermes Patch · Fork By Ridan
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { makeEventBuffer } from '../src/Socket/event-buffer.js';
import { getCacheStats } from '../src/Socket/cache-stats.js';
import { makeLibSignalRepository } from '../src/Signal/libsignal.js';

const logger = { info() {}, debug() {}, warn() {}, error() {}, trace() {}, child() { return this; } };

test('event buffer getStats menghitung isi buffer dan reset saat flush', () => {
    const ev = makeEventBuffer(logger);
    const awal = ev.getStats();
    assert.equal(awal.isBuffering, false);
    assert.equal(awal.bufferCount, 0);
    assert.equal(awal.historyCache, 0);
    assert.equal(awal.historySets.chats, 0);
    assert.equal(awal.historySets.contacts, 0);
    assert.equal(awal.historySets.messages, 0);
    assert.equal(awal.messageUpserts, 0);

    ev.buffer();
    ev.emit('messaging-history.set', {
        chats: [{ id: '628111@s.whatsapp.net' }, { id: '123@g.us' }],
        contacts: [{ id: '628111@s.whatsapp.net', notify: 'Budi' }],
        messages: [{ key: { remoteJid: '123@g.us', id: 'M1', fromMe: false }, message: { conversation: 'halo' } }],
        isLatest: true
    });
    ev.emit('messages.upsert', {
        messages: [{ key: { remoteJid: '628111@s.whatsapp.net', id: 'M2', fromMe: false }, message: { conversation: 'tes' } }],
        type: 'notify'
    });
    ev.on('groups.update', () => {});

    const saatBuffer = ev.getStats();
    assert.equal(saatBuffer.isBuffering, true);
    assert.equal(saatBuffer.bufferCount, 1);
    assert.equal(saatBuffer.historySets.chats, 2);
    assert.equal(saatBuffer.historySets.contacts, 1);
    assert.equal(saatBuffer.historySets.messages, 1);
    assert.equal(saatBuffer.historyCache, 4);
    assert.equal(saatBuffer.messageUpserts, 1);
    assert.equal(saatBuffer.listeners['groups.update'], 1);
    assert.equal(typeof saatBuffer.listeners.event, 'number');

    ev.flush();
    const setelahFlush = ev.getStats();
    assert.equal(setelahFlush.isBuffering, false);
    assert.equal(setelahFlush.bufferCount, 0);
    assert.equal(setelahFlush.historySets.chats, 0);
    assert.equal(setelahFlush.historySets.messages, 0);
    assert.equal(setelahFlush.messageUpserts, 0);
    assert.equal(setelahFlush.historyCache, 4, 'historyCache sengaja bertahan antar flush');

    ev.destroy();
});

test('signal repository getCacheStats melaporkan cache LRU nyata', () => {
    const keys = { get: async () => ({}), set: async () => {} };
    const repo = makeLibSignalRepository({ creds: {}, keys }, logger);
    const stats = repo.getCacheStats();
    assert.equal(stats.lidMappings.size, 0);
    assert.equal(typeof stats.lidMappings.max, 'number');
    assert.equal(stats.usernameMappings.size, 0);
    assert.equal(typeof stats.usernameMappings.max, 'number');
    assert.equal(stats.migratedSessions, 0);
});

test('getCacheStats mengumpulkan cache socket dan extra', () => {
    const ev = makeEventBuffer(logger);
    ev.on('messages.upsert', () => {});
    const sock = {
        ev,
        placeholderResendCache: new Map([['a', 1], ['b', 2]]),
        outboundResendCache: { size: 3, max: 50 },
        userDevicesCache: new Map(),
        mediaCache: { size: 1 },
        messageRetryManager: {
            recentMessagesMap: { size: 4, max: 100 },
            messageKeyIndex: new Map([['x', 1]]),
            sessionRecreateHistory: { size: 2 },
            retryCounters: { size: 5 },
            baseKeys: { size: 6 }
        },
        signalRepository: {
            getCacheStats: () => ({ lidMappings: { size: 7, max: 20000 }, migratedSessions: 8 })
        }
    };

    const hasil = getCacheStats(sock, { mediaCache: { size: 9, max: 10 } });
    assert.equal(hasil.eventBuffer.listeners['messages.upsert'], 1);
    assert.equal(hasil.eventBuffer.isBuffering, false);
    assert.deepEqual(hasil.caches.placeholderResend, { size: 2 });
    assert.deepEqual(hasil.caches.outboundResend, { size: 3, max: 50 });
    assert.deepEqual(hasil.caches.userDevices, { size: 0 });
    assert.deepEqual(hasil.caches.media, { size: 9, max: 10 });
    assert.equal(hasil.caches.msgRetryCounter, null);
    assert.equal(hasil.caches.callOffer, null);
    assert.deepEqual(hasil.caches.messageRetry, {
        recentMessages: { size: 4, max: 100 },
        messageKeyIndex: { size: 1 },
        sessionRecreateHistory: { size: 2 },
        retryCounters: { size: 5 },
        baseKeys: { size: 6 }
    });
    assert.deepEqual(hasil.caches.signalRepository, { lidMappings: { size: 7, max: 20000 }, migratedSessions: 8 });

    const kosong = getCacheStats(null);
    assert.equal(kosong.eventBuffer, null);
    assert.equal(kosong.caches.placeholderResend, null);
    assert.equal(kosong.caches.messageRetry, null);
    assert.equal(kosong.caches.signalRepository, null);

    ev.destroy();
});

test('getCacheStats aman untuk cache dari cacheRefs dan cache yang melempar error', () => {
    const sock = {
        ev: { getStats() { throw new Error('rusak'); } },
        cacheRefs: {
            mediaCache: { size: 11, max: 100 },
            msgRetryCounterCache: { get size() { throw new Error('proxy mati'); } },
            callOfferCache: new Map([['x', 1]])
        },
        signalRepository: { getCacheStats() { throw new Error('rusak'); } }
    };
    const hasil = getCacheStats(sock);
    assert.equal(hasil.eventBuffer, null);
    assert.deepEqual(hasil.caches.media, { size: 11, max: 100 });
    assert.equal(hasil.caches.msgRetryCounter, null);
    assert.deepEqual(hasil.caches.callOffer, { size: 1 });
    assert.equal(hasil.caches.signalRepository, null);
});
