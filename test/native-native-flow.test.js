import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import { checkNativeFlowButtons, getNativeFlowNameByButtonName, isWebSupportedButtonName } from '../src/messages/native-flow.js';

const require = createRequire(import.meta.url);
const native = (() => {
    try {
        return require('../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

const BUTTON_NAMES = [
    'quick_reply', 'cta_call', 'cta_url', 'cta_catalog', 'catalog_message', 'cta_copy',
    'review_and_pay', 'payment_info', 'review_order', 'order_status', 'payment_status',
    'payment_method', 'open_webview', 'message_with_link_status', 'galaxy_message',
    'payment_reminder', 'booking_confirmation', 'call_permission_request', 'payment_request',
    'api_signup', 'inapp_signup', 'cta_app', 'form_message', 'account_authentication_request',
    'address_message', 'mpm', 'menu_options', 'unknown_button', 'constructor', 'toString'
];

test('native native-flow: lookup & dukungan web sama dengan JS', { skip: !native }, () => {
    for (const name of BUTTON_NAMES) {
        assert.equal(native.nativeFlowNameByButtonName(name) ?? undefined, getNativeFlowNameByButtonName(name), name);
        assert.equal(native.isWebSupportedButtonName(name), isWebSupportedButtonName(name), name);
    }
});

test('fuzz 300 daftar tombol acak: checkNativeFlowButtons native sama dengan JS', { skip: !native }, () => {
    let seed = 20261221;
    const rng = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const pick = (arr) => arr[Math.floor(rng() * arr.length) % arr.length];
    for (let i = 0; i < 300; i++) {
        const count = Math.floor(rng() * 12);
        const buttons = Array.from({ length: count }, () => pick(BUTTON_NAMES));
        const js = checkNativeFlowButtons(buttons);
        const rs = native.checkNativeFlowButtons(buttons);
        assert.deepEqual(
            { ok: rs.ok, limit: rs.limit, problems: rs.problems, unsupported: rs.unsupported },
            js,
            JSON.stringify(buttons)
        );
    }
});
