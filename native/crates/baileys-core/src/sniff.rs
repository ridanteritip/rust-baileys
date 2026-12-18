//! Port of `src/media/sniff.js`.

pub fn is_webp(buffer: &[u8]) -> bool {
    buffer.len() >= 12 && &buffer[0..4] == b"RIFF" && &buffer[8..12] == b"WEBP"
}

pub fn is_iso_bmff(buffer: &[u8]) -> bool {
    buffer.len() >= 12 && &buffer[4..8] == b"ftyp"
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

pub fn is_ogg_opus(buffer: &[u8]) -> bool {
    buffer.len() >= 4 && &buffer[0..4] == b"OggS" && contains(buffer, b"OpusHead")
}

pub fn is_animated_webp(buffer: &[u8]) -> bool {
    let mut offset = 12usize;
    while offset + 8 <= buffer.len() {
        let chunk = &buffer[offset..offset + 4];
        let size = u32::from_le_bytes([
            buffer[offset + 4],
            buffer[offset + 5],
            buffer[offset + 6],
            buffer[offset + 7],
        ]) as usize;
        if chunk == b"ANIM" || chunk == b"ANMF" {
            return true;
        }
        if chunk == b"VP8X" && offset + 8 < buffer.len() && (buffer[offset + 8] & 0x02) != 0 {
            return true;
        }
        offset = offset.saturating_add(8 + size + (size % 2));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn riff(chunk: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(b"WEBP");
        out.extend_from_slice(chunk);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        if payload.len() % 2 == 1 {
            out.push(0);
        }
        out
    }

    #[test]
    fn detects_webp_and_bmff() {
        let webp = riff(b"VP8 ", &[1, 2, 3, 4]);
        assert!(is_webp(&webp));
        assert!(!is_webp(b"RIFFxxxxWAVE"));
        let mp4 = b"....ftypisom....".to_vec();
        assert!(is_iso_bmff(&mp4));
        assert!(!is_iso_bmff(b"short"));
    }

    #[test]
    fn detects_ogg_opus() {
        let mut ogg = b"OggS".to_vec();
        ogg.extend_from_slice(&[0, 0]);
        ogg.extend_from_slice(b"OpusHead");
        assert!(is_ogg_opus(&ogg));
        assert!(!is_ogg_opus(b"OggS\x00\x00vorbis"));
    }

    #[test]
    fn detects_animated_webp() {
        assert!(is_animated_webp(&riff(b"ANIM", &[0, 0, 0, 0])));
        assert!(is_animated_webp(&riff(b"VP8X", &[0x02, 0, 0, 0])));
        assert!(!is_animated_webp(&riff(b"VP8X", &[0x00, 0, 0, 0])));
        assert!(!is_animated_webp(&riff(b"VP8 ", &[1, 2, 3, 4])));
    }
}
