import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);

export const nativeAddon = process.env.RUST_BAILEYS_DISABLE_NATIVE ? null : (() => {
    try {
        return require('../../native/baileys-node.node');
    }
    catch {
        return null;
    }
})();

export const NATIVE_JID = Boolean(nativeAddon?.jidNormalizedUser);
