//! Port of `src/media/audio-duration.js` (jalur buffer, sync).

const CHUNK_SIZE: usize = 64 * 1024;
const MAX_FRAMES: usize = 1 << 20;
const MAX_MP4_BOXES: usize = 65536;
const MAX_EDIT_LIST_ENTRIES: u32 = 64;
const OGG_HEADER_SIZE: usize = 27;
const OGG_MAX_PAGE_SIZE: usize = OGG_HEADER_SIZE + 255 + 255 * 255;
const MAX_OGG_TAIL_CANDIDATES: usize = 64;
const MAX_RIFF_CHUNKS: usize = 256;
const MAX_ID3_TAGS: usize = 4;

const ADTS_SAMPLE_RATES: [f64; 13] = [
    96e3, 88200.0, 64e3, 48e3, 44100.0, 32e3, 24e3, 22050.0, 16e3, 12e3, 11025.0, 8e3, 7350.0,
];
const AMR_NB_FRAME_SIZES: [usize; 16] = [13, 14, 16, 18, 20, 21, 27, 32, 6, 1, 1, 1, 1, 1, 1, 1];
const AMR_WB_FRAME_SIZES: [usize; 16] = [18, 24, 33, 37, 41, 47, 51, 59, 61, 6, 1, 1, 1, 1, 1, 1];

const MP3_BITRATES_V1L1: [f64; 15] = [
    0.0, 32.0, 64.0, 96.0, 128.0, 160.0, 192.0, 224.0, 256.0, 288.0, 320.0, 352.0, 384.0, 416.0,
    448.0,
];
const MP3_BITRATES_V1L2: [f64; 15] = [
    0.0, 32.0, 48.0, 56.0, 64.0, 80.0, 96.0, 112.0, 128.0, 160.0, 192.0, 224.0, 256.0, 320.0, 384.0,
];
const MP3_BITRATES_V1L3: [f64; 15] = [
    0.0, 32.0, 40.0, 48.0, 56.0, 64.0, 80.0, 96.0, 112.0, 128.0, 160.0, 192.0, 224.0, 256.0, 320.0,
];
const MP3_BITRATES_V2L1: [f64; 15] = [
    0.0, 32.0, 48.0, 56.0, 64.0, 80.0, 96.0, 112.0, 128.0, 144.0, 160.0, 176.0, 192.0, 224.0, 256.0,
];
const MP3_BITRATES_V2L23: [f64; 15] = [
    0.0, 8.0, 16.0, 24.0, 32.0, 40.0, 48.0, 56.0, 64.0, 80.0, 96.0, 112.0, 128.0, 144.0, 160.0,
];

struct Source<'a> {
    data: &'a [u8],
}

impl<'a> Source<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    fn size(&self) -> usize {
        self.data.len()
    }

    fn read(&self, offset: usize, length: usize) -> &'a [u8] {
        if offset >= self.data.len() {
            return &[];
        }
        let cap = length.min(CHUNK_SIZE * 2);
        let end = offset.saturating_add(cap).min(self.data.len());
        &self.data[offset..end]
    }
}

fn get<'a>(src: &Source<'a>, offset: usize, length: usize) -> Option<&'a [u8]> {
    if offset.checked_add(length)? > src.size() {
        None
    } else {
        Some(&src.data[offset..offset + length])
    }
}

fn starts_with(data: &[u8], text: &[u8], offset: usize) -> bool {
    data.len() >= offset + text.len() && &data[offset..offset + text.len()] == text
}

fn last_index_of(hay: &[u8], needle: &[u8], from: Option<usize>) -> Option<usize> {
    if hay.len() < needle.len() || needle.is_empty() {
        return None;
    }
    let max_start = hay.len() - needle.len();
    let start = match from {
        Some(f) => f.min(max_start),
        None => max_start,
    };
    (0..=start)
        .rev()
        .find(|&i| &hay[i..i + needle.len()] == needle)
}

fn u16_le(data: &[u8], at: usize) -> Option<u16> {
    data.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn u32_le(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn i32_le(data: &[u8], at: usize) -> Option<i32> {
    data.get(at..at + 4)
        .map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u32_be(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn u64_be(data: &[u8], at: usize) -> Option<u64> {
    data.get(at..at + 8)
        .map(|s| u64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

#[derive(Clone, Copy)]
struct Mp4Box {
    typ: [u8; 4],
    start: usize,
    end: usize,
}

fn read_mp4_boxes(src: &Source, start: usize, end: usize, budget: &mut usize) -> Vec<Mp4Box> {
    let mut boxes = Vec::new();
    let mut offset = start;
    while offset + 8 <= end && *budget > 0 {
        *budget -= 1;
        let header = src.read(offset, 16);
        if header.len() < 8 {
            break;
        }
        let mut size = u32_be(header, 0).unwrap_or(0) as u64;
        let mut header_size = 8usize;
        if size == 1 {
            if header.len() < 16 {
                break;
            }
            size = u64_be(header, 8).unwrap_or(0);
            header_size = 16;
        } else if size == 0 {
            size = (end - offset) as u64;
        }
        if size < header_size as u64 || size > (end - offset) as u64 {
            break;
        }
        let typ = [header[4], header[5], header[6], header[7]];
        boxes.push(Mp4Box {
            typ,
            start: offset + header_size,
            end: offset + size as usize,
        });
        offset += size as usize;
    }
    boxes
}

fn read_mp4_box_data<'a>(src: &'a Source<'a>, mp4_box: &Mp4Box, length: usize) -> &'a [u8] {
    src.read(mp4_box.start, length.min(mp4_box.end - mp4_box.start))
}

fn read_mp4_children(src: &Source, mp4_box: Option<&Mp4Box>, budget: &mut usize) -> Vec<Mp4Box> {
    match mp4_box {
        Some(b) => read_mp4_boxes(src, b.start, b.end, budget),
        None => Vec::new(),
    }
}

#[derive(Clone, Copy)]
struct TimedHeader {
    timescale: f64,
    duration: f64,
}

fn read_mp4_timed_header(src: &Source, mp4_box: Option<&Mp4Box>) -> Option<TimedHeader> {
    let mp4_box = mp4_box?;
    let data = read_mp4_box_data(src, mp4_box, 32);
    let is_v1 = data.first() == Some(&1);
    let first = data.first().copied();
    if (first != Some(0) && !is_v1) || data.len() < if is_v1 { 32 } else { 20 } {
        return None;
    }
    let timescale = u32_be(data, if is_v1 { 20 } else { 12 })? as f64;
    let duration = if is_v1 {
        u64_be(data, 24)? as f64
    } else {
        u32_be(data, 16)? as f64
    };
    let unknown = if is_v1 { u64::MAX } else { u32::MAX as u64 } as f64;
    if timescale == 0.0 || duration == 0.0 || duration == unknown {
        return None;
    }
    Some(TimedHeader {
        timescale,
        duration,
    })
}

fn read_mp4_edit_list_duration(src: &Source, elst: &Mp4Box) -> Option<f64> {
    let header = read_mp4_box_data(src, elst, 8);
    if header.len() < 8 || header[0] > 1 {
        return None;
    }
    let is_v1 = header[0] == 1;
    let entry_size = if is_v1 { 20 } else { 12 };
    let count = u32_be(header, 4)?;
    if count == 0 || count > MAX_EDIT_LIST_ENTRIES {
        return None;
    }
    let need = 8 + count as usize * entry_size;
    let data = read_mp4_box_data(src, elst, need);
    if data.len() < need {
        return None;
    }
    let mut total = 0.0f64;
    for i in 0..count as usize {
        let entry = 8 + i * entry_size;
        total += if is_v1 {
            u64_be(data, entry)? as f64
        } else {
            u32_be(data, entry)? as f64
        };
    }
    if total == 0.0 {
        None
    } else {
        Some(total)
    }
}

struct FullBox<'a> {
    version: u8,
    flags: u32,
    data: &'a [u8],
}

fn read_mp4_full_box<'a>(
    src: &'a Source<'a>,
    mp4_box: Option<&Mp4Box>,
    length: usize,
) -> Option<FullBox<'a>> {
    let data: &'a [u8] = match mp4_box {
        Some(b) => read_mp4_box_data(src, b, length),
        None => &[],
    };
    if data.len() >= 4 {
        Some(FullBox {
            version: data[0],
            flags: u32_be(data, 0)? & 16777215,
            data,
        })
    } else {
        None
    }
}

fn read_mp4_field(
    full: &FullBox,
    offset: usize,
    offset_v1: usize,
    wide_in_v1: bool,
) -> Option<f64> {
    let at = if full.version != 0 { offset_v1 } else { offset };
    let is_wide = full.version == 1 && wide_in_v1;
    if full.version > 1 || full.data.len() < at + if is_wide { 8 } else { 4 } {
        return None;
    }
    if is_wide {
        u64_be(full.data, at).map(|v| v as f64)
    } else {
        u32_be(full.data, at).map(|v| v as f64)
    }
}

fn read_mp4_trun_duration(
    src: &Source,
    trun_box: &Mp4Box,
    default_duration: Option<f64>,
    walked: &mut usize,
) -> Option<f64> {
    let trun = read_mp4_full_box(src, Some(trun_box), 8)?;
    if trun.data.len() < 8 {
        return None;
    }
    let count = u32_be(trun.data, 4)?;
    if trun.flags & 256 == 0 {
        return default_duration.map(|d| count as f64 * d);
    }
    let record_size = 4 * [256u32, 512, 1024, 2048]
        .iter()
        .filter(|flag| trun.flags & *flag != 0)
        .count();
    let first = trun_box.start
        + 8
        + if trun.flags & 1 != 0 { 4 } else { 0 }
        + if trun.flags & 4 != 0 { 4 } else { 0 };
    *walked = walked.wrapping_add(count as usize);
    if first + count as usize * record_size > trun_box.end || *walked > MAX_FRAMES {
        return None;
    }
    let mut total = 0.0f64;
    for i in 0..count as usize {
        let record = get(src, first + i * record_size, 4)?;
        total += u32_be(record, 0)? as f64;
    }
    Some(total)
}

fn read_mp4_fragments_duration(
    src: &Source,
    top_level: &[Mp4Box],
    budget: &mut usize,
    track_id: f64,
    trex_default_duration: Option<f64>,
) -> Option<f64> {
    let mut walked = 0usize;
    let mut total = 0.0f64;
    for moof in top_level.iter().filter(|b| &b.typ == b"moof") {
        let moof_children = read_mp4_children(src, Some(moof), budget);
        for traf in moof_children.iter().filter(|b| &b.typ == b"traf") {
            let traf_children = read_mp4_children(src, Some(traf), budget);
            let tfhd_box = traf_children.iter().find(|b| &b.typ == b"tfhd");
            let Some(tfhd) = read_mp4_full_box(src, tfhd_box, 28) else {
                continue;
            };
            if tfhd.data.len() < 8 || u32_be(tfhd.data, 4)? as f64 != track_id {
                continue;
            }
            let duration_offset = 8
                + if tfhd.flags & 1 != 0 { 8 } else { 0 }
                + if tfhd.flags & 2 != 0 { 4 } else { 0 };
            let default_duration = if tfhd.flags & 8 != 0 && tfhd.data.len() >= duration_offset + 4
            {
                u32_be(tfhd.data, duration_offset).map(|v| v as f64)
            } else {
                trex_default_duration
            };
            for trun_box in traf_children.iter().filter(|b| &b.typ == b"trun") {
                let duration =
                    read_mp4_trun_duration(src, trun_box, default_duration, &mut walked)?;
                total += duration;
            }
        }
    }
    if total == 0.0 {
        None
    } else {
        Some(total)
    }
}

fn read_mp4_duration(src: &Source) -> Option<f64> {
    let mut budget = MAX_MP4_BOXES;
    let top_level = read_mp4_boxes(src, 0, src.size(), &mut budget);
    let moov = top_level.iter().find(|b| &b.typ == b"moov").copied();
    let moov_children = read_mp4_children(src, moov.as_ref(), &mut budget);
    let mvhd_box = moov_children.iter().find(|b| &b.typ == b"mvhd").copied();
    let mvhd = read_mp4_timed_header(src, mvhd_box.as_ref());
    let mut sound_track: Option<(f64, f64)> = None;
    for trak in moov_children.iter().filter(|b| &b.typ == b"trak") {
        let trak_children = read_mp4_children(src, Some(trak), &mut budget);
        let mdia = trak_children.iter().find(|b| &b.typ == b"mdia").copied();
        let mdia_children = read_mp4_children(src, mdia.as_ref(), &mut budget);
        let hdlr = mdia_children.iter().find(|b| &b.typ == b"hdlr").copied();
        let is_sound = match hdlr {
            Some(h) => {
                let data = read_mp4_box_data(src, &h, 12);
                data.len() >= 12 && &data[8..12] == b"soun"
            }
            None => false,
        };
        if !is_sound {
            continue;
        }
        let edts = trak_children.iter().find(|b| &b.typ == b"edts").copied();
        let elst = read_mp4_children(src, edts.as_ref(), &mut budget)
            .into_iter()
            .find(|b| &b.typ == b"elst");
        let edited = match (&mvhd, &elst) {
            (Some(_), Some(e)) => read_mp4_edit_list_duration(src, e),
            _ => None,
        };
        if let (Some(mvhd), Some(edited)) = (mvhd, edited) {
            return Some(edited / mvhd.timescale);
        }
        let mdhd_box = mdia_children.iter().find(|b| &b.typ == b"mdhd").copied();
        let mdhd = read_mp4_timed_header(src, mdhd_box.as_ref());
        if let Some(mdhd) = mdhd {
            return Some(mdhd.duration / mdhd.timescale);
        }
        let tkhd_box = trak_children.iter().find(|b| &b.typ == b"tkhd").copied();
        let tkhd = read_mp4_full_box(src, tkhd_box.as_ref(), 24);
        let mdhd_header = read_mp4_full_box(src, mdhd_box.as_ref(), 24);
        let id = tkhd.as_ref().and_then(|t| read_mp4_field(t, 12, 20, false));
        let timescale = mdhd_header
            .as_ref()
            .and_then(|t| read_mp4_field(t, 12, 20, false));
        sound_track = match (id, timescale) {
            (Some(id), Some(timescale)) if id != 0.0 && timescale != 0.0 => Some((id, timescale)),
            _ => None,
        };
        break;
    }
    if let Some(mvhd) = mvhd {
        return Some(mvhd.duration / mvhd.timescale);
    }
    let mvex = moov_children.iter().find(|b| &b.typ == b"mvex").copied();
    let mvex_children = read_mp4_children(src, mvex.as_ref(), &mut budget);
    let mehd_box = mvex_children.iter().find(|b| &b.typ == b"mehd").copied();
    let mehd = read_mp4_full_box(src, mehd_box.as_ref(), 12);
    let mvhd_header = read_mp4_full_box(src, mvhd_box.as_ref(), 24);
    let movie_timescale = mvhd_header
        .as_ref()
        .and_then(|h| read_mp4_field(h, 12, 20, false));
    let fragment_duration = mehd.as_ref().and_then(|h| read_mp4_field(h, 4, 4, true));
    if let (Some(timescale), Some(duration)) = (movie_timescale, fragment_duration) {
        if timescale != 0.0 && duration != 0.0 {
            return Some(duration / timescale);
        }
    }
    let (track_id, track_timescale) = sound_track?;
    let mut trex_default_duration = None;
    for trex_box in mvex_children.iter().filter(|b| &b.typ == b"trex") {
        let trex = read_mp4_box_data(src, trex_box, 20);
        if trex.len() >= 20 && u32_be(trex, 4).map(|v| v as f64) == Some(track_id) {
            trex_default_duration = u32_be(trex, 12).map(|v| v as f64);
        }
    }
    let total = read_mp4_fragments_duration(
        src,
        &top_level,
        &mut budget,
        track_id,
        trex_default_duration,
    )?;
    if total == 0.0 {
        None
    } else {
        Some(total / track_timescale)
    }
}

fn ogg_crc(page: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut value = (i as u32) << 24;
        for _ in 0..8 {
            value = if value & 0x80000000 != 0 {
                (value << 1) ^ 79764919
            } else {
                value << 1
            };
        }
        *slot = value;
    }
    let mut crc: u32 = 0;
    for (i, byte) in page.iter().enumerate() {
        let b = if (22..26).contains(&i) {
            0
        } else {
            *byte as u32
        };
        crc = (crc << 8) ^ table[(((crc >> 24) ^ b) & 255) as usize];
    }
    crc
}

#[derive(Clone, Copy)]
struct OggPage {
    serial: u32,
    granule: Option<f64>,
    payload_start: usize,
    end: usize,
}

fn parse_ogg_page(data: &[u8], offset: usize, check_crc: bool) -> Option<OggPage> {
    if offset + OGG_HEADER_SIZE > data.len()
        || !starts_with(data, b"OggS", offset)
        || data[offset + 4] != 0
    {
        return None;
    }
    let segment_count = data[offset + 26] as usize;
    let payload_start = offset + OGG_HEADER_SIZE + segment_count;
    if payload_start > data.len() {
        return None;
    }
    let mut end = payload_start;
    for i in 0..segment_count {
        end += data[offset + OGG_HEADER_SIZE + i] as usize;
    }
    if end > data.len()
        || (check_crc
            && ogg_crc(&data[offset..end]) != u32_le(data, offset + 22).unwrap_or(u32::MAX))
    {
        return None;
    }
    let low = u32_le(data, offset + 6)? as f64;
    let high = i32_le(data, offset + 10)?;
    let granule = if high < 0 || high > 2097151 {
        None
    } else {
        Some(high as f64 * 4294967296.0 + low)
    };
    Some(OggPage {
        serial: u32_le(data, offset + 14)?,
        granule,
        payload_start,
        end,
    })
}

struct OggInfo {
    sample_rate: f64,
    pre_skip: f64,
}

fn read_ogg_stream_info(data: &[u8], page: &OggPage) -> Option<OggInfo> {
    let packet = &data[page.payload_start..page.end];
    if starts_with(packet, b"OpusHead", 0) && packet.len() >= 19 {
        return Some(OggInfo {
            sample_rate: 48000.0,
            pre_skip: u16_le(packet, 10)? as f64,
        });
    }
    if starts_with(packet, b"\x01vorbis", 0) && packet.len() >= 16 {
        return Some(OggInfo {
            sample_rate: u32_le(packet, 12)? as f64,
            pre_skip: 0.0,
        });
    }
    if starts_with(packet, b"\x7fFLAC", 0) && starts_with(packet, b"fLaC", 9) && packet.len() >= 30
    {
        return Some(OggInfo {
            sample_rate: ((packet[27] as i32) << 12
                | (packet[28] as i32) << 4
                | (packet[29] as i32) >> 4) as f64,
            pre_skip: 0.0,
        });
    }
    None
}

fn read_ogg_duration(src: &Source) -> Option<f64> {
    let head = src.read(0, OGG_MAX_PAGE_SIZE);
    let first = parse_ogg_page(head, 0, true)?;
    let info = read_ogg_stream_info(head, &first)?;
    if info.sample_rate == 0.0 {
        return None;
    }
    let tail_start = src.size().saturating_sub(2 * OGG_MAX_PAGE_SIZE);
    let tail = src.read(tail_start, src.size() - tail_start);
    let mut offset = last_index_of(tail, b"OggS", None);
    for _ in 0..MAX_OGG_TAIL_CANDIDATES {
        let Some(at) = offset else {
            return None;
        };
        if let Some(page) = parse_ogg_page(tail, at, true) {
            if page.serial == first.serial {
                if let Some(granule) = page.granule {
                    let samples = granule - info.pre_skip;
                    return if samples > 0.0 {
                        Some(samples / info.sample_rate)
                    } else {
                        None
                    };
                }
            }
        }
        offset = if at > 0 {
            last_index_of(tail, b"OggS", Some(at - 1))
        } else {
            None
        };
    }
    None
}

fn read_flac_duration(src: &Source, start: usize) -> Option<f64> {
    let data = src.read(start, 26);
    if data.len() < 26 || !starts_with(data, b"fLaC", 0) || (data[4] & 127) != 0 {
        return None;
    }
    let sample_rate =
        ((data[18] as i32) << 12 | (data[19] as i32) << 4 | (data[20] as i32) >> 4) as f64;
    let samples = (data[21] & 15) as f64 * 4294967296.0 + u32_be(data, 22)? as f64;
    if sample_rate != 0.0 && samples != 0.0 {
        Some(samples / sample_rate)
    } else {
        None
    }
}

fn read_wav_duration(src: &Source) -> Option<f64> {
    let mut byte_rate: Option<f64> = None;
    let mut offset = 12usize;
    for _ in 0..MAX_RIFF_CHUNKS {
        if offset + 8 > src.size() {
            break;
        }
        let header = src.read(offset, 20);
        if header.len() < 8 {
            break;
        }
        let id = &header[0..4];
        let size = u32_le(header, 4)? as usize;
        if id == b"fmt " {
            if size < 16 || header.len() < 20 {
                return None;
            }
            byte_rate = u32_le(header, 16).map(|v| v as f64);
        } else if id == b"data" {
            let available = src.size() - offset - 8;
            let data_size = if size == 0 || size == u32::MAX as usize || size > available {
                available
            } else {
                size
            };
            return match byte_rate {
                Some(rate) if rate != 0.0 => Some(data_size as f64 / rate),
                _ => None,
            };
        }
        offset += 8 + size + (size % 2);
    }
    None
}

fn count_frames<F>(src: &Source, start: usize, header_size: usize, frame_at: F) -> f64
where
    F: Fn(&[u8]) -> Option<(usize, f64)>,
{
    let mut offset = start;
    let mut samples = 0.0f64;
    let mut frames = 0usize;
    while frames < MAX_FRAMES {
        let frame = match get(src, offset, header_size) {
            Some(header) => frame_at(header),
            None => None,
        };
        let Some((length, frame_samples)) = frame else {
            break;
        };
        if offset + length > src.size() {
            break;
        }
        samples += frame_samples;
        offset += length;
        frames += 1;
    }
    if frames == MAX_FRAMES && offset < src.size() {
        samples *= (src.size() - start) as f64 / (offset - start) as f64;
    }
    samples
}

fn is_adts_header(data: &[u8], offset: usize) -> bool {
    data.len() >= offset + 7 && data[offset] == 255 && (data[offset + 1] & 246) == 240
}

fn read_adts_duration(src: &Source, start: usize) -> Option<f64> {
    let first = src.read(start, 7);
    let sample_rate_index = first.get(2).map(|b| (b >> 2) & 15).unwrap_or(0);
    let sample_rate = ADTS_SAMPLE_RATES.get(sample_rate_index as usize).copied();
    if !is_adts_header(first, 0) || sample_rate.unwrap_or(0.0) == 0.0 {
        return None;
    }
    let samples = count_frames(src, start, 7, |header| {
        let length = ((header[3] & 3) as usize) << 11
            | (header[4] as usize) << 3
            | (header[5] as usize) >> 5;
        if !is_adts_header(header, 0) || ((header[2] >> 2) & 15) != sample_rate_index || length < 7
        {
            return None;
        }
        Some((length, ((header[6] & 3) + 1) as f64 * 1024.0))
    });
    Some(samples / sample_rate?)
}

fn read_amr_duration(src: &Source, start: usize, frame_sizes: &[usize; 16]) -> f64 {
    let samples = count_frames(src, start, 1, |header| {
        if header[0] & 128 != 0 {
            return None;
        }
        Some((frame_sizes[((header[0] >> 3) & 15) as usize], 1.0))
    });
    samples * 0.02
}

struct Mp3Header {
    bitrate: f64,
    sample_rate: f64,
    samples: f64,
    length: usize,
    side_info: usize,
}

fn parse_mp3_header(data: &[u8], offset: usize) -> Option<Mp3Header> {
    if offset + 4 > data.len() || data[offset] != 255 || (data[offset + 1] & 224) != 224 {
        return None;
    }
    let version = (data[offset + 1] >> 3) & 3;
    let layer = (data[offset + 1] >> 1) & 3;
    let bitrate_index = (data[offset + 2] >> 4) as usize;
    let sample_rate = match version {
        3 => [44100.0, 48000.0, 32000.0]
            .get(((data[offset + 2] >> 2) & 3) as usize)
            .copied(),
        2 => [22050.0, 24000.0, 16000.0]
            .get(((data[offset + 2] >> 2) & 3) as usize)
            .copied(),
        0 => [11025.0, 12000.0, 8000.0]
            .get(((data[offset + 2] >> 2) & 3) as usize)
            .copied(),
        _ => None,
    };
    let padding = ((data[offset + 2] >> 1) & 1) as f64;
    let mono = data[offset + 3] >> 6 == 3;
    let Some(sample_rate) = sample_rate else {
        return None;
    };
    if version == 1 || layer == 0 {
        return None;
    }
    let is_v1 = version == 3;
    let table = if layer == 3 {
        if is_v1 {
            &MP3_BITRATES_V1L1
        } else {
            &MP3_BITRATES_V2L1
        }
    } else if is_v1 {
        if layer == 2 {
            &MP3_BITRATES_V1L2
        } else {
            &MP3_BITRATES_V1L3
        }
    } else {
        &MP3_BITRATES_V2L23
    };
    let bitrate = table.get(bitrate_index).copied().unwrap_or(0.0) * 1e3;
    if bitrate == 0.0 {
        return None;
    }
    let samples = if layer == 3 {
        384.0
    } else if layer == 1 && !is_v1 {
        576.0
    } else {
        1152.0
    };
    let length = if layer == 3 {
        ((12.0 * bitrate / sample_rate).floor() + padding) * 4.0
    } else {
        ((samples / 8.0) * bitrate / sample_rate).floor() + padding
    };
    let side_info = if is_v1 {
        if mono {
            17
        } else {
            32
        }
    } else if mono {
        9
    } else {
        17
    };
    Some(Mp3Header {
        bitrate,
        sample_rate,
        samples,
        length: length as usize,
        side_info,
    })
}

fn read_mp3_duration(src: &Source, start: usize, search_for_sync: bool) -> Option<f64> {
    let data = src.read(start, CHUNK_SIZE);
    let limit = if search_for_sync {
        (data.len() as isize - 4).max(-1)
    } else {
        0
    };
    let mut offset = 0usize;
    let mut frame: Option<Mp3Header> = None;
    while (offset as isize) <= limit {
        let parsed = parse_mp3_header(data, offset);
        let next = offset + parsed.as_ref().map(|f| f.length).unwrap_or(0);
        if parsed.is_some() {
            let next_header = parse_mp3_header(data, next).is_some();
            let reached_end = next >= data.len() && start + data.len() >= src.size();
            if next_header || reached_end {
                frame = parsed;
                break;
            }
        }
        offset += 1;
    }
    let frame = frame?;
    let xing = offset + 4 + frame.side_info;
    if starts_with(data, b"Xing", xing) || starts_with(data, b"Info", xing) {
        let flags = if data.len() >= xing + 12 {
            u32_be(data, xing + 4).unwrap_or(0)
        } else {
            0
        };
        if flags & 1 != 0 {
            return Some(u32_be(data, xing + 8)? as f64 * frame.samples / frame.sample_rate);
        }
    }
    let vbri = offset + 4 + 32;
    if starts_with(data, b"VBRI", vbri) && data.len() >= vbri + 18 {
        return Some(u32_be(data, vbri + 14)? as f64 * frame.samples / frame.sample_rate);
    }
    let end = if src.size() >= 128 && starts_with(src.read(src.size() - 128, 3), b"TAG", 0) {
        src.size() - 128
    } else {
        src.size()
    };
    let audio_bytes = end as isize - start as isize - offset as isize;
    if audio_bytes > 0 {
        Some(audio_bytes as f64 * 8.0 / frame.bitrate)
    } else {
        None
    }
}

fn skip_id3_tags(src: &Source) -> usize {
    let mut offset = 0usize;
    for _ in 0..MAX_ID3_TAGS {
        let header = src.read(offset, 10);
        if header.len() < 10 || !starts_with(header, b"ID3", 0) {
            break;
        }
        let size = ((header[6] as usize) << 21)
            | ((header[7] as usize) << 14)
            | ((header[8] as usize) << 7)
            | header[9] as usize;
        let has_footer = (header[5] & 16) != 0;
        offset += 10 + size + if has_footer { 10 } else { 0 };
    }
    offset
}

const MP4_TOP_LEVEL_BOXES: [&[u8]; 7] = [
    b"ftyp", b"moov", b"mdat", b"free", b"skip", b"wide", b"pnot",
];

pub fn audio_duration(data: &[u8]) -> Option<f64> {
    let src = Source::new(data);
    let head = src.read(0, 16);
    let duration = if starts_with(head, b"OggS", 0) {
        read_ogg_duration(&src)
    } else if starts_with(head, b"RIFF", 0) && starts_with(head, b"WAVE", 8) {
        read_wav_duration(&src)
    } else if starts_with(head, b"#!AMR-WB\n", 0) {
        Some(read_amr_duration(&src, 9, &AMR_WB_FRAME_SIZES))
    } else if starts_with(head, b"#!AMR\n", 0) {
        Some(read_amr_duration(&src, 6, &AMR_NB_FRAME_SIZES))
    } else if head.len() >= 8 && MP4_TOP_LEVEL_BOXES.contains(&&head[4..8]) {
        read_mp4_duration(&src)
    } else {
        let start = skip_id3_tags(&src);
        let frame = src.read(start, 4);
        if starts_with(frame, b"fLaC", 0) {
            read_flac_duration(&src, start)
        } else if is_adts_header(src.read(start, 7), 0) {
            read_adts_duration(&src, start)
        } else if start > 0 || parse_mp3_header(frame, 0).is_some() {
            read_mp3_duration(&src, start, start > 0)
        } else {
            None
        }
    };
    match duration {
        Some(d) if d.is_finite() && d > 0.0 && d <= 4294967295.0 => Some(d),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(samples: u32, sample_rate: u32) -> Vec<u8> {
        let data_len = samples * 2;
        let byte_rate = sample_rate * 2;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        out.resize(out.len() + data_len as usize, 0);
        out
    }

    #[test]
    fn reads_wav_duration() {
        let file = wav(22050, 44100);
        let duration = audio_duration(&file).expect("duration");
        assert!((duration - 0.5).abs() < 1e-9);
    }

    #[test]
    fn counts_amr_frames() {
        let mut file = b"#!AMR\n".to_vec();
        for _ in 0..10 {
            let mut frame = vec![0u8; 32];
            frame[0] = 7 << 3;
            file.extend_from_slice(&frame);
        }
        let duration = audio_duration(&file).expect("duration");
        assert!((duration - 0.2).abs() < 1e-9);
    }

    #[test]
    fn rejects_unknown_and_short_input() {
        assert!(audio_duration(&[]).is_none());
        assert!(audio_duration(b"not audio at all").is_none());
    }
}
