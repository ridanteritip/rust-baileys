// Implementasi JS murni; dipakai sebagai fallback native dan referensi parity test.
export const normalizeVoiceTextJs = value => String(value ?? '')
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .replace(/\s+/g, ' ')
    .trim();
