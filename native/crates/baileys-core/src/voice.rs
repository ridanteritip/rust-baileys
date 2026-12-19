//! Port of `src/media/voice.js` (bagian teks): normalizeVoiceText, matchVoiceWakePhrase,
//! removeVoiceWakePhrase.

use regex::Regex;
use std::cmp::Reverse;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

fn re_marks() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\p{M}").expect("regex marks"))
}

fn re_non_alnum() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[^\p{L}\p{N}]+").expect("regex non-alnum"))
}

fn re_ws() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s+").expect("regex ws"))
}

pub fn normalize_voice_text(value: &str) -> String {
    let decomposed: String = value.nfkd().collect();
    let stripped = re_marks().replace_all(&decomposed, "").to_lowercase();
    let spaced = re_non_alnum().replace_all(&stripped, " ");
    let squeezed = re_ws().replace_all(&spaced, " ");
    squeezed.trim().to_string()
}

pub struct VoiceWakeMatch {
    pub phrase: String,
    pub normalized_phrase: String,
    pub normalized_transcript: String,
}

pub fn match_voice_wake_phrase(transcript: &str, phrases: &[String]) -> Option<VoiceWakeMatch> {
    let normalized_transcript = normalize_voice_text(transcript);
    if normalized_transcript.is_empty() {
        return None;
    }
    let mut candidates: Vec<(String, String)> = Vec::new();
    for phrase in phrases {
        let normalized = normalize_voice_text(phrase);
        if normalized.is_empty() {
            continue;
        }
        let raw = phrase.trim().to_string();
        match candidates
            .iter_mut()
            .find(|(_, existing)| *existing == normalized)
        {
            Some((slot, _)) => *slot = raw,
            None => candidates.push((raw, normalized)),
        }
    }
    candidates.sort_by_key(|(_, normalized)| Reverse(normalized.encode_utf16().count()));
    let padded = format!(" {normalized_transcript} ");
    for (raw, normalized) in candidates {
        if padded.contains(&format!(" {normalized} ")) {
            return Some(VoiceWakeMatch {
                phrase: raw,
                normalized_phrase: normalized,
                normalized_transcript,
            });
        }
    }
    None
}

pub fn remove_voice_wake_phrase(transcript: &str, wake_phrase: &str) -> String {
    let normalized_transcript = normalize_voice_text(transcript);
    let normalized_phrase = normalize_voice_text(wake_phrase);
    if normalized_phrase.is_empty() {
        return normalized_transcript;
    }
    let mut words: Vec<&str> = normalized_transcript.split(' ').collect();
    let phrase_words: Vec<&str> = normalized_phrase.split(' ').collect();
    if phrase_words.len() <= words.len() {
        for index in 0..=(words.len() - phrase_words.len()) {
            if phrase_words
                .iter()
                .enumerate()
                .all(|(offset, word)| words[index + offset] == *word)
            {
                words.drain(index..index + phrase_words.len());
                break;
            }
        }
    }
    words.join(" ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_accents_and_punctuation() {
        assert_eq!(
            normalize_voice_text("  Halo, DUNIA!! café  "),
            "halo dunia cafe"
        );
        assert_eq!(normalize_voice_text(""), "");
        assert_eq!(normalize_voice_text("!!!"), "");
    }

    #[test]
    fn matches_longest_wake_phrase() {
        let phrases = vec!["hey".to_string(), "hey bot".to_string()];
        let found = match_voice_wake_phrase("Hey bot, play music", &phrases).expect("match");
        assert_eq!(found.phrase, "hey bot");
        assert_eq!(found.normalized_phrase, "hey bot");
        assert!(match_voice_wake_phrase("play music", &phrases).is_none());
    }

    #[test]
    fn removes_wake_phrase_words() {
        assert_eq!(
            remove_voice_wake_phrase("Hey Bot play music", "hey bot"),
            "play music"
        );
        assert_eq!(remove_voice_wake_phrase("play music", ""), "play music");
    }
}
