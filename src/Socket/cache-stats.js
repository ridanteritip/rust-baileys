// Hermes Patch · Fork By Ridan
// Helper ukuran cache runtime Baileys (event buffer, signal repository, cache config).

const ukuran = (cache) => {
    if (!cache) return null;
    if (typeof cache.size === 'number') return cache.size;
    if (typeof cache.length === 'number') return cache.length;
    if (typeof cache.size === 'function') {
        try {
            return cache.size();
        } catch {
            return null;
        }
    }
    if (cache instanceof Map || cache instanceof Set) return cache.size;
    return null;
};

const info = (cache) => {
    if (!cache) return null;
    try {
        const hasil = { size: ukuran(cache) };
        if (typeof cache.max === 'number') hasil.max = cache.max;
        if (typeof cache.calculatedSize === 'number') hasil.calculatedSize = cache.calculatedSize;
        return hasil;
    } catch {
        return null;
    }
};

export const getCacheStats = (sock, extra = {}) => {
    const ambil = (nama) => extra?.[nama] ?? sock?.[nama] ?? sock?.cacheRefs?.[nama] ?? null;
    const ev = sock?.ev;
    const signal = sock?.signalRepository;
    const retry = sock?.messageRetryManager;
    let eventBuffer = null;
    try {
        if (typeof ev?.getStats === 'function') eventBuffer = ev.getStats();
    } catch {
        eventBuffer = null;
    }
    let signalRepository = null;
    if (signal) {
        try {
            signalRepository = typeof signal.getCacheStats === 'function'
                ? signal.getCacheStats()
                : {
                    lidMappings: info(signal.lidMapping?.mappingCache),
                    usernameMappings: info(signal.usernameMapping?.mappingCache)
                };
        } catch {
            signalRepository = null;
        }
    }
    return {
        eventBuffer,
        caches: {
            placeholderResend: info(ambil('placeholderResendCache')),
            outboundResend: info(ambil('outboundResendCache')),
            userDevices: info(ambil('userDevicesCache')),
            media: info(ambil('mediaCache')),
            msgRetryCounter: info(ambil('msgRetryCounterCache')),
            callOffer: info(ambil('callOfferCache')),
            messageRetry: retry ? {
                recentMessages: info(retry.recentMessagesMap),
                messageKeyIndex: info(retry.messageKeyIndex),
                sessionRecreateHistory: info(retry.sessionRecreateHistory),
                retryCounters: info(retry.retryCounters),
                baseKeys: info(retry.baseKeys)
            } : null,
            signalRepository
        }
    };
};
