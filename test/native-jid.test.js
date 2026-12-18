import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { jidDecode, jidEncode, jidNormalizedUser } from '../src/WABinary/jid-utils.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

test('binding native JID tersedia lewat native/baileys-node.node', { skip: !native }, () => {
    assert.equal(native.coreVersion(), '0.1.0');
});

test('native jidNormalizedUser sama dengan JS', { skip: !native }, () => {
    const kasus = [
        '628111:5@s.whatsapp.net', '628111@c.us', '777@lid', 'abc_1:2@g.us',
        'x@hosted.lid', '123:9@lid', 'abc@bot', 'tanpa-at'
    ];
    for (const jid of kasus) {
        assert.equal(native.jidNormalizedUser(jid), jidNormalizedUser(jid), `jidNormalizedUser(${jid})`);
    }
    assert.equal(native.jidNormalizedUser(''), jidNormalizedUser(''));
});

test('native jidDecode sama dengan JS', { skip: !native }, () => {
    const norm = (v) => v ? { server: v.server, user: v.user, domainType: v.domainType, device: v.device ?? null } : null;
    for (const jid of ['628111_3:2@c.us', 'abc@lid', 'abc@hosted', 'x@hosted.lid', 'tanpa-at']) {
        assert.deepEqual(norm(native.jidDecode(jid)), norm(jidDecode(jid)), `jidDecode(${jid})`);
    }
});

test('native jidEncode sama dengan JS', { skip: !native }, () => {
    const kasus = [
        ['628111', 's.whatsapp.net', 2, null],
        ['628111', 's.whatsapp.net', null, 1],
        ['', '', null, null]
    ];
    for (const [user, server, device, agent] of kasus) {
        const js = jidEncode(user, server, device ?? undefined, agent ?? undefined);
        assert.equal(native.jidEncode(user, server, device, agent), js, `jidEncode(${user},${server})`);
    }
});

test('loader addon menghormati RUST_BAILEYS_DISABLE_NATIVE', () => {
    const keluaran = execFileSync(process.execPath, ['--input-type=module', '-e',
        "import { NATIVE_JID } from './src/native/addon.js'; console.log(NATIVE_JID);"
    ], {
        cwd: process.cwd(),
        encoding: 'utf8',
        env: { ...process.env, RUST_BAILEYS_DISABLE_NATIVE: '1' }
    }).trim();
    assert.equal(keluaran, 'false');
});
