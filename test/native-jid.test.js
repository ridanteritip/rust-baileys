import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { jidDecode, jidEncode, jidNormalizedUser } from '../src/WABinary/jid-utils.js';
import { NATIVE_JID } from '../src/native/addon.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

test('binding native JID terdeteksi saat baileys-node.node tersedia', { skip: !native }, () => {
    assert.equal(NATIVE_JID, true);
    assert.equal(native.coreVersion(), '0.1.0');
});

test('jidNormalizedUser via native sama dengan tabel perilaku JS', { skip: !native }, () => {
    const kasus = [
        ['628111:5@s.whatsapp.net', '628111@s.whatsapp.net'],
        ['628111@c.us', '628111@s.whatsapp.net'],
        ['777@lid', '777@lid'],
        ['abc_1:2@g.us', 'abc@g.us'],
        ['x@hosted.lid', 'x@hosted.lid'],
        ['123:9@lid', '123@lid'],
        ['abc@bot', 'abc@bot'],
        ['tanpa-at', ''],
        [undefined, ''],
        [null, '']
    ];
    for (const [masuk, keluar] of kasus) {
        assert.equal(jidNormalizedUser(masuk), keluar, `jidNormalizedUser(${masuk})`);
    }
});

test('jidDecode via native mempertahankan bentuk objek JS', { skip: !native }, () => {
    assert.deepEqual(jidDecode('628111_3:2@c.us'), {
        server: 'c.us',
        user: '628111',
        domainType: 3,
        device: 2
    });
    const lid = jidDecode('abc@lid');
    assert.equal(lid.domainType, 1);
    assert.equal(lid.device, undefined);
    assert.equal(jidDecode('tanpa-at'), undefined);
});

test('jidEncode via native sama dengan format JS', { skip: !native }, () => {
    assert.equal(jidEncode('628111', 's.whatsapp.net', 2), '628111:2@s.whatsapp.net');
    assert.equal(jidEncode('628111', 's.whatsapp.net', undefined, 1), '628111_1@s.whatsapp.net');
    assert.equal(jidEncode('', ''), '@lid');
});

test('fallback JS tetap jalan saat native dimatikan lewat env', () => {
    const keluaran = execFileSync(process.execPath, ['--input-type=module', '-e',
        "import { NATIVE_JID } from './src/native/addon.js'; import { jidNormalizedUser, jidDecode } from './src/WABinary/jid-utils.js'; console.log(NATIVE_JID, jidNormalizedUser('628111:5@s.whatsapp.net'), jidDecode('628111_3:2@c.us').device);"
    ], {
        cwd: process.cwd(),
        encoding: 'utf8',
        env: { ...process.env, RUST_BAILEYS_DISABLE_NATIVE: '1' }
    }).trim();
    assert.equal(keluaran, 'false 628111@s.whatsapp.net 2');
});
