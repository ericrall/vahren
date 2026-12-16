//! On-Device Private Longitudinal Memory Engine (strictly in volatile RAM).
//!
//! Indexes decrypted journal entries solely in memory while the vault is unlocked — NEVER writes
//! plaintext search indexes, embeddings, or theme caches to SQLite or disk.
//! Provides BM25-weighted semantic relatedness across years of notes, recurring theme extraction,
//! writing cadence, and bounded local-AI context windows for `127.0.0.1` models.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;

use flate2::read::ZlibDecoder;
use serde::{Deserialize, Serialize};

use crate::chat::{ChatCitation, is_chat_record};
use crate::crypto::format_iso_utc;
use crate::store::JournalRecord;

const STOP_WORDS: &[&str] = &[
    "about", "above", "after", "again", "against", "almost", "alone", "along", "already", "also",
    "always", "among", "another", "around", "because", "before", "being", "below", "between",
    "both", "cannot", "could", "doing", "during", "each", "either", "enough", "even", "every",
    "first", "from", "further", "going", "have", "having", "here", "hers", "herself", "himself",
    "into", "itself", "just", "keep", "know", "last", "later", "like", "little", "long", "made",
    "make", "many", "maybe", "might", "more", "most", "much", "must", "myself", "need", "never",
    "next", "none", "nothing", "once", "only", "other", "ours", "ourselves", "over", "own",
    "really", "right", "same", "should", "since", "some", "something", "still", "such", "take",
    "than", "that", "their", "theirs", "them", "themselves", "then", "there", "these", "they",
    "thing", "things", "think", "this", "those", "though", "through", "time", "today", "together",
    "told", "under", "until", "very", "want", "week", "well", "were", "what", "when", "where",
    "which", "while", "with", "within", "without", "would", "year", "years", "your", "yours",
    "yourself",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeCluster {
    pub theme: String,
    pub entry_count: usize,
    pub sample_record_ids: Vec<String>,
    pub latest_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyCadence {
    pub month: String,
    pub entry_count: usize,
    pub word_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMatch {
    pub record_id: String,
    pub title: String,
    pub created_at: u64,
    pub created_utc: String,
    pub snippet: String,
    pub shared_terms: Vec<String>,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryOverview {
    pub total_entries: usize,
    pub total_words: usize,
    pub distinct_active_days: usize,
    pub earliest_utc: Option<String>,
    pub latest_utc: Option<String>,
    pub top_themes: Vec<ThemeCluster>,
    pub monthly_cadence: Vec<MonthlyCadence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateContextWindow {
    pub matched_count: usize,
    pub related: Vec<MemoryMatch>,
    pub formatted_prompt_context: String,
}

fn is_stop_word(w: &str) -> bool {
    STOP_WORDS.binary_search(&w).is_ok()
}

fn tokenize_terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                buf.push(lc);
            }
        } else if !buf.is_empty() {
            if buf.len() >= 4 && !is_stop_word(&buf) && !buf.chars().all(|c| c.is_ascii_digit()) {
                out.push(std::mem::take(&mut buf));
            } else {
                buf.clear();
            }
        }
    }
    if buf.len() >= 4 && !is_stop_word(&buf) && !buf.chars().all(|c| c.is_ascii_digit()) {
        out.push(buf);
    }
    out
}

fn record_term_weights(rec: &JournalRecord) -> HashMap<String, f32> {
    let mut weights: HashMap<String, f32> = HashMap::new();
    for tok in tokenize_terms(&rec.body) {
        *weights.entry(tok).or_insert(0.0) += 1.0;
    }
    for tok in tokenize_terms(&rec.title) {
        *weights.entry(tok).or_insert(0.0) += 2.2;
    }
    for tag in &rec.tags {
        let clean = tag.trim().trim_start_matches('#').to_ascii_lowercase();
        if clean.len() >= 2 {
            *weights.entry(clean).or_insert(0.0) += 3.0;
        }
    }
    weights
}

/// Computes a purely in-RAM overview of an individual's journal history, recurring themes,
/// and monthly reflection cadence.
pub fn build_memory_overview(records: &[JournalRecord]) -> MemoryOverview {
    let active: Vec<&JournalRecord> = records
        .iter()
        .filter(|r| r.trashed_at.is_none() && !is_chat_record(r))
        .collect();

    if active.is_empty() {
        return MemoryOverview {
            total_entries: 0,
            total_words: 0,
            distinct_active_days: 0,
            earliest_utc: None,
            latest_utc: None,
            top_themes: Vec::new(),
            monthly_cadence: Vec::new(),
        };
    }

    let mut total_words = 0usize;
    let mut days: HashSet<u64> = HashSet::new();
    let mut earliest = u64::MAX;
    let mut latest = 0u64;
    let mut monthly: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut theme_hits: HashMap<String, (Vec<String>, u64)> = HashMap::new();

    for rec in &active {
        let words = rec.body.split_whitespace().count() + rec.title.split_whitespace().count();
        total_words += words;
        days.insert(rec.created_at / 86_400);
        earliest = earliest.min(rec.created_at);
        latest = latest.max(rec.created_at);

        let iso = format_iso_utc(rec.created_at);
        let month_key = iso.get(..7).unwrap_or("unknown").to_string();
        let entry = monthly.entry(month_key).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += words;

        // Track unique terms/tags per record so one long rant doesn't dominate global themes
        let mut seen_in_rec: HashSet<String> = HashSet::new();
        for tag in &rec.tags {
            let clean = tag.trim().trim_start_matches('#').to_ascii_lowercase();
            if clean.len() >= 2 {
                seen_in_rec.insert(clean);
            }
        }
        for tok in tokenize_terms(&rec.title)
            .into_iter()
            .chain(tokenize_terms(&rec.body))
        {
            seen_in_rec.insert(tok);
        }
        for term in seen_in_rec {
            let hit = theme_hits.entry(term).or_insert_with(|| (Vec::new(), 0));
            hit.0.push(rec.id.clone());
            hit.1 = hit.1.max(rec.created_at);
        }
    }

    let mut themes: Vec<ThemeCluster> = theme_hits
        .into_iter()
        .filter(|(_, (ids, _))| ids.len() >= 2 || active.len() <= 2)
        .map(|(theme, (mut ids, ts))| {
            let entry_count = ids.len();
            ids.truncate(5);
            ThemeCluster {
                theme,
                entry_count,
                sample_record_ids: ids,
                latest_utc: format_iso_utc(ts),
            }
        })
        .collect();
    themes.sort_by(|a, b| {
        b.entry_count
            .cmp(&a.entry_count)
            .then_with(|| a.theme.cmp(&b.theme))
    });
    themes.truncate(8);

    let monthly_cadence = monthly
        .into_iter()
        .rev()
        .take(12)
        .map(|(month, (entry_count, word_count))| MonthlyCadence {
            month,
            entry_count,
            word_count,
        })
        .collect();

    MemoryOverview {
        total_entries: active.len(),
        total_words,
        distinct_active_days: days.len(),
        earliest_utc: Some(format_iso_utc(earliest)),
        latest_utc: Some(format_iso_utc(latest)),
        top_themes: themes,
        monthly_cadence,
    }
}

/// Finds semantically related past entries strictly in RAM using TF-IDF / BM25-weighted overlap.
pub fn find_related_memories(
    records: &[JournalRecord],
    target_record_id: Option<&str>,
    query_text: &str,
    query_tags: &[String],
    max_results: usize,
) -> Vec<MemoryMatch> {
    let active: Vec<&JournalRecord> = records
        .iter()
        .filter(|r| r.trashed_at.is_none() && !is_chat_record(r))
        .collect();
    if active.is_empty() || max_results == 0 {
        return Vec::new();
    }

    // Build document frequency table strictly in RAM
    let n_docs = active.len() as f32;
    let mut doc_freq: HashMap<String, usize> = HashMap::new();
    let mut doc_weights: Vec<(&JournalRecord, HashMap<String, f32>)> =
        Vec::with_capacity(active.len());

    for rec in active {
        let w = record_term_weights(rec);
        for term in w.keys() {
            *doc_freq.entry(term.clone()).or_insert(0) += 1;
        }
        doc_weights.push((rec, w));
    }

    let mut query_terms: HashMap<String, f32> = HashMap::new();
    for tok in tokenize_terms(query_text) {
        *query_terms.entry(tok).or_insert(0.0) += 1.0;
    }
    for tag in query_tags {
        let clean = tag.trim().trim_start_matches('#').to_ascii_lowercase();
        if clean.len() >= 2 {
            *query_terms.entry(clean).or_insert(0.0) += 3.0;
        }
    }
    if query_terms.is_empty() {
        return Vec::new();
    }

    let mut scored: Vec<MemoryMatch> = Vec::new();
    for (rec, w) in doc_weights {
        if target_record_id == Some(rec.id.as_str()) {
            continue;
        }
        let doc_len = w.values().sum::<f32>().max(1.0);
        let mut score = 0.0f32;
        let mut shared: Vec<(String, f32)> = Vec::new();

        for (q_term, q_w) in &query_terms {
            if let Some(&tf) = w.get(q_term) {
                let df = *doc_freq.get(q_term).unwrap_or(&1) as f32;
                let idf = ((n_docs + 1.0) / (df + 0.5)).ln().max(0.2);
                let bm25_tf = (tf * 2.2) / (tf + 1.2 * (0.5 + 0.5 * (doc_len / 40.0)));
                let contrib = q_w * bm25_tf * idf;
                score += contrib;
                shared.push((q_term.clone(), contrib));
            }
        }

        if score > 0.0 {
            shared.sort_by(|a, b| b.1.total_cmp(&a.1));
            let shared_terms: Vec<String> = shared.into_iter().take(5).map(|(t, _)| t).collect();
            let snippet: String = rec
                .body
                .replace('\n', " ")
                .chars()
                .take(160)
                .collect();
            scored.push(MemoryMatch {
                record_id: rec.id.clone(),
                title: rec.title.clone(),
                created_at: rec.created_at,
                created_utc: format_iso_utc(rec.created_at),
                snippet,
                shared_terms,
                score: (score * 100.0).round() / 100.0,
            });
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.created_at.cmp(&a.created_at))
    });
    scored.truncate(max_results);
    scored
}

/// Builds a bounded, strictly local context window of past related entries for `127.0.0.1` AI.
pub fn build_private_context_window(
    records: &[JournalRecord],
    target_record_id: Option<&str>,
    query_text: &str,
    query_tags: &[String],
    max_entries: usize,
    max_chars: usize,
) -> PrivateContextWindow {
    let related = find_related_memories(
        records,
        target_record_id,
        query_text,
        query_tags,
        max_entries,
    );
    let mut formatted = String::new();
    for m in &related {
        let line = format!(
            "- [{}] {} (themes: {}): {}\n",
            m.created_utc.get(..10).unwrap_or(&m.created_utc),
            m.title,
            m.shared_terms.join(", "),
            m.snippet
        );
        if formatted.len() + line.len() > max_chars {
            break;
        }
        formatted.push_str(&line);
    }

    PrivateContextWindow {
        matched_count: related.len(),
        related,
        formatted_prompt_context: formatted,
    }
}

/// Extracts readable text from a PDF byte buffer strictly in volatile RAM (zero temp files on
/// disk, zero unsafe code, handles both raw and `/FlateDecode` compressed content streams).
pub fn extract_pdf_text_in_ram(pdf_bytes: &[u8]) -> Result<String, String> {
    if pdf_bytes.len() < 5 || !pdf_bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
        return Err("Attachment is not a valid PDF document.".into());
    }
    const MAX_OUT_CHARS: usize = 36_000;
    const MAX_STREAM_INFLATE: u64 = 4 * 1024 * 1024;
    let mut collected = String::new();

    // Scan all `stream ... endstream` sections in the PDF
    let mut pos = 0usize;
    while pos < pdf_bytes.len() && collected.len() < MAX_OUT_CHARS {
        let Some(rel_start) = find_subslice(&pdf_bytes[pos..], b"stream") else {
            break;
        };
        let stream_kw = pos + rel_start;
        // Skip false matches inside `endstream`
        if stream_kw >= 3 && &pdf_bytes[stream_kw - 3..stream_kw] == b"end" {
            pos = stream_kw + 6;
            continue;
        }
        let mut data_start = stream_kw + 6;
        if data_start < pdf_bytes.len() && pdf_bytes[data_start] == b'\r' {
            data_start += 1;
        }
        if data_start < pdf_bytes.len() && pdf_bytes[data_start] == b'\n' {
            data_start += 1;
        }
        let Some(rel_end) = find_subslice(&pdf_bytes[data_start..], b"endstream") else {
            break;
        };
        let mut data_end = data_start + rel_end;
        while data_end > data_start
            && matches!(pdf_bytes[data_end - 1], b'\n' | b'\r')
        {
            data_end -= 1;
        }
        let raw_stream = &pdf_bytes[data_start..data_end];
        let dict_window_start = stream_kw.saturating_sub(256);
        let dict_slice = &pdf_bytes[dict_window_start..stream_kw];
        let looks_flate = find_subslice(dict_slice, b"FlateDecode").is_some();

        let decoded: Vec<u8> = if looks_flate {
            let mut dec = ZlibDecoder::new(raw_stream).take(MAX_STREAM_INFLATE);
            let mut out = Vec::new();
            if dec.read_to_end(&mut out).is_ok() && !out.is_empty() {
                out
            } else {
                Vec::new()
            }
        } else {
            raw_stream.to_vec()
        };

        if !decoded.is_empty() {
            extract_pdf_text_operators(&decoded, &mut collected, MAX_OUT_CHARS);
        }
        pos = data_start + rel_end + 9;
    }

    let cleaned = normalize_extracted_text(&collected);
    if cleaned.is_empty() {
        return Err("No selectable text found in this PDF (it may be a scanned image PDF).".into());
    }
    Ok(cleaned)
}

/// Extracts UTF-8 text from plain text, Markdown, JSON, CSV, or PDF attachments strictly in RAM.
pub fn extract_attachment_text_in_ram(
    filename: &str,
    mime_type: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let lower_name = filename.to_ascii_lowercase();
    let lower_mime = mime_type.to_ascii_lowercase();
    if lower_mime.contains("pdf") || lower_name.ends_with(".pdf") {
        return extract_pdf_text_in_ram(bytes);
    }
    if lower_mime.starts_with("text/")
        || lower_mime.contains("json")
        || lower_mime.contains("xml")
        || lower_name.ends_with(".md")
        || lower_name.ends_with(".txt")
        || lower_name.ends_with(".csv")
        || lower_name.ends_with(".json")
    {
        let text = String::from_utf8_lossy(bytes);
        let trimmed: String = text.trim().chars().take(36_000).collect();
        if trimmed.is_empty() {
            return Err("Text attachment is empty.".into());
        }
        return Ok(trimmed);
    }
    Err(format!(
        "Attachment '{filename}' ({mime_type}) is binary and does not contain extractable text."
    ))
}

/// Builds bounded, volatile-RAM Vault & PDF RAG context plus explicit source citations for a
/// private chat turn. When `high_isolation` is true, automatic BM25 scanning across all notes is
/// skipped and only explicitly pinned notes/PDFs enter the prompt.
pub fn build_chat_rag_context(
    records: &[JournalRecord],
    pinned_record_ids: &[String],
    pinned_attachments: &[(String, String, String)], // (record_id, filename, extracted_text)
    query: &str,
    auto_memory: bool,
    high_isolation: bool,
    max_chars: usize,
) -> (String, Vec<ChatCitation>) {
    let note_records: Vec<JournalRecord> = records
        .iter()
        .filter(|r| r.trashed_at.is_none() && !is_chat_record(r))
        .cloned()
        .collect();

    let mut prompt_block = String::new();
    let mut citations: Vec<ChatCitation> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. Always include user-pinned vault notes first
    for pid in pinned_record_ids {
        if let Some(rec) = note_records.iter().find(|r| &r.id == pid) {
            let excerpt: String = rec.body.trim().chars().take(2400).collect();
            let block = format!(
                "### Pinned Vault Note: {} ({})\n{}\n\n",
                rec.title,
                format_iso_utc(rec.updated_at).get(..10).unwrap_or(""),
                excerpt
            );
            if prompt_block.len() + block.len() <= max_chars {
                prompt_block.push_str(&block);
                seen_ids.insert(rec.id.clone());
                citations.push(ChatCitation {
                    record_id: rec.id.clone(),
                    title: rec.title.clone(),
                    snippet: rec.body.trim().chars().take(140).collect(),
                });
            }
        }
    }

    // 2. Include extracted text from encrypted attachments belonging to pinned records (in RAM)
    for (rec_id, fname, text) in pinned_attachments {
        let excerpt: String = text.trim().chars().take(3200).collect();
        let block = format!("### Pinned Document Attachment: {fname}\n{excerpt}\n\n");
        if prompt_block.len() + block.len() <= max_chars {
            prompt_block.push_str(&block);
            citations.push(ChatCitation {
                record_id: rec_id.clone(),
                title: format!("PDF/Doc: {fname}"),
                snippet: excerpt.chars().take(140).collect(),
            });
        }
    }

    // 3. Optional automatic in-RAM BM25 retrieval across vault notes (disabled in High Isolation)
    if auto_memory && !high_isolation && !query.trim().is_empty() && prompt_block.len() < max_chars {
        let remaining = max_chars.saturating_sub(prompt_block.len());
        let ctx = build_private_context_window(&note_records, None, query, &[], 4, remaining);
        for m in ctx.related {
            if seen_ids.contains(&m.record_id) {
                continue;
            }
            if let Some(rec) = note_records.iter().find(|r| r.id == m.record_id) {
                let excerpt: String = rec.body.trim().chars().take(1200).collect();
                let block = format!(
                    "### Related Vault Memory: {} ({})\n{}\n\n",
                    rec.title,
                    m.created_utc.get(..10).unwrap_or(&m.created_utc),
                    excerpt
                );
                if prompt_block.len() + block.len() > max_chars {
                    break;
                }
                prompt_block.push_str(&block);
                seen_ids.insert(m.record_id.clone());
                citations.push(ChatCitation {
                    record_id: m.record_id,
                    title: m.title,
                    snippet: m.snippet,
                });
            }
        }
    }

    (prompt_block, citations)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn extract_pdf_text_operators(stream: &[u8], out: &mut String, max_chars: usize) {
    let mut i = 0usize;
    let len = stream.len();
    let mut in_text_obj = false;
    while i < len && out.len() < max_chars {
        if !in_text_obj {
            if i + 2 <= len
                && &stream[i..i + 2] == b"BT"
                && (i == 0 || !stream[i - 1].is_ascii_alphanumeric())
                && (i + 2 == len || !stream[i + 2].is_ascii_alphanumeric())
            {
                in_text_obj = true;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if i + 2 <= len
            && &stream[i..i + 2] == b"ET"
            && (i == 0 || !stream[i - 1].is_ascii_alphanumeric())
            && (i + 2 == len || !stream[i + 2].is_ascii_alphanumeric())
        {
            in_text_obj = false;
            if !out.ends_with('\n') {
                out.push('\n');
            }
            i += 2;
            continue;
        }
        match stream[i] {
            b'(' => {
                let (text, next_i) = parse_pdf_literal_string(stream, i);
                if !text.is_empty() {
                    out.push_str(&text);
                }
                i = next_i;
            }
            b'<' if i + 1 < len && stream[i + 1] != b'<' => {
                let (text, next_i) = parse_pdf_hex_string(stream, i);
                if !text.is_empty() {
                    out.push_str(&text);
                }
                i = next_i;
            }
            b'T' if i + 1 < len && matches!(stream[i + 1], b'd' | b'D' | b'*') => {
                if !out.ends_with('\n') && !out.ends_with(' ') {
                    out.push(' ');
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
}

fn parse_pdf_literal_string(stream: &[u8], start: usize) -> (String, usize) {
    let mut i = start + 1;
    let mut depth = 1usize;
    let mut raw: Vec<u8> = Vec::new();
    while i < stream.len() && depth > 0 {
        let b = stream[i];
        if b == b'\\' && i + 1 < stream.len() {
            let next = stream[i + 1];
            match next {
                b'n' => {
                    raw.push(b'\n');
                    i += 2;
                }
                b'r' => {
                    raw.push(b'\r');
                    i += 2;
                }
                b't' => {
                    raw.push(b'\t');
                    i += 2;
                }
                b'(' | b')' | b'\\' => {
                    raw.push(next);
                    i += 2;
                }
                b'0'..=b'7' => {
                    let mut val = (next - b'0') as u32;
                    let mut adv = 2;
                    for k in 0..2 {
                        if i + 2 + k < stream.len()
                            && (b'0'..=b'7').contains(&stream[i + 2 + k])
                        {
                            val = (val << 3) + (stream[i + 2 + k] - b'0') as u32;
                            adv += 1;
                        } else {
                            break;
                        }
                    }
                    raw.push((val & 0xFF) as u8);
                    i += adv;
                }
                _ => {
                    raw.push(next);
                    i += 2;
                }
            }
        } else if b == b'(' {
            depth += 1;
            raw.push(b);
            i += 1;
        } else if b == b')' {
            depth -= 1;
            if depth > 0 {
                raw.push(b);
            }
            i += 1;
        } else {
            raw.push(b);
            i += 1;
        }
    }
    (decode_pdf_bytes_to_string(&raw), i)
}

fn parse_pdf_hex_string(stream: &[u8], start: usize) -> (String, usize) {
    let mut i = start + 1;
    let mut hex_digits: Vec<u8> = Vec::new();
    while i < stream.len() && stream[i] != b'>' {
        if stream[i].is_ascii_hexdigit() {
            hex_digits.push(stream[i]);
        }
        i += 1;
    }
    if i < stream.len() && stream[i] == b'>' {
        i += 1;
    }
    if hex_digits.len() % 2 == 1 {
        hex_digits.push(b'0');
    }
    let bytes = hex::decode(&hex_digits).unwrap_or_default();
    (decode_pdf_bytes_to_string(&bytes), i)
}

fn decode_pdf_bytes_to_string(raw: &[u8]) -> String {
    if raw.len() >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
        let u16s: Vec<u16> = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_be_bytes)
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    raw.iter()
        .map(|&b| {
            if b == b'\n' || b == b'\r' || b == b'\t' || (0x20..=0x7E).contains(&b) {
                b as char
            } else if b >= 0xA0 {
                char::from(b)
            } else {
                ' '
            }
        })
        .collect()
}

fn normalize_extracted_text(s: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in s.lines() {
        let compact = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !compact.is_empty() {
            lines.push(compact);
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::RecordFate;

    fn sample_rec(id: &str, title: &str, body: &str, tags: &[&str], ts: u64) -> JournalRecord {
        JournalRecord {
            id: id.into(),
            chamber: "inner-hearth".into(),
            title: title.into(),
            body: body.into(),
            created_at: ts,
            updated_at: ts,
            fate: RecordFate::Incinerate,
            pbee_sealed: false,
            reflections: vec![],
            tags: tags.iter().map(|s| (*s).to_string()).collect(),
            trashed_at: None,
        }
    }

    #[test]
    fn longitudinal_memory_links_related_years_and_extracts_themes() {
        let recs = vec![
            sample_rec(
                "r1",
                "Burnout at the hospital",
                "Working back-to-back night shifts left me exhausted and questioning medicine.",
                &["career", "health"],
                1_700_000_000,
            ),
            sample_rec(
                "r2",
                "Garden tomatoes",
                "Planted basil and heirloom tomatoes along the back fence.",
                &["garden"],
                1_710_000_000,
            ),
            sample_rec(
                "r3",
                "Leaving night shifts behind",
                "Finally moved off hospital night shifts after months of burnout recovery.",
                &["career", "recovery"],
                1_730_000_000,
            ),
        ];

        let overview = build_memory_overview(&recs);
        assert_eq!(overview.total_entries, 3);
        assert!(overview.top_themes.iter().any(|t| t.theme == "career"));

        let matches = find_related_memories(
            &recs,
            Some("r3"),
            "Leaving night shifts behind after hospital burnout",
            &["career".into()],
            3,
        );
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].record_id, "r1");
        assert!(matches[0].shared_terms.iter().any(|t| t == "career" || t == "burnout"));

        let ctx = build_private_context_window(
            &recs,
            Some("r3"),
            "hospital burnout night shifts",
            &["career".into()],
            3,
            400,
        );
        assert_eq!(ctx.matched_count, 1);
        assert!(ctx.formatted_prompt_context.contains("Burnout at the hospital"));
    }

    #[test]
    fn pdf_in_ram_extraction_handles_flatedecode_and_chat_rag_citations() {
        use flate2::Compression;
        use flate2::write::ZlibEncoder;
        use std::io::Write;

        let content = b"BT /F1 12 Tf (Confidential Lab Result: Vitamin D 42 ng/mL) Tj T* (Follow up with clinician in 90 days.) Tj ET";
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(content).unwrap();
        let compressed = enc.finish().unwrap();

        let mut pdf = b"%PDF-1.4\n1 0 obj\n<< /Length 99 /Filter /FlateDecode >>\nstream\n".to_vec();
        pdf.extend_from_slice(&compressed);
        pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF\n");

        let extracted = extract_pdf_text_in_ram(&pdf).unwrap();
        assert!(extracted.contains("Confidential Lab Result: Vitamin D 42 ng/mL"));
        assert!(extracted.contains("Follow up with clinician in 90 days."));

        let recs = vec![sample_rec(
            "r1",
            "Annual Physical Notes",
            "Doctor asked me to monitor vitamin levels and sleep quality.",
            &["health"],
            1_750_000_000,
        )];
        let (rag_block, cites) = build_chat_rag_context(
            &recs,
            &["r1".into()],
            &[("r1".into(), "lab-report.pdf".into(), extracted)],
            "What were my lab results?",
            true,
            false,
            8000,
        );
        assert!(rag_block.contains("Annual Physical Notes"));
        assert!(rag_block.contains("Vitamin D 42 ng/mL"));
        assert_eq!(cites.len(), 2);

        // In High Isolation mode, auto_memory does not scan unpinned notes
        let (iso_block, iso_cites) = build_chat_rag_context(
            &recs,
            &[],
            &[],
            "vitamin levels sleep quality",
            true,
            true,
            8000,
        );
        assert!(iso_block.is_empty());
        assert!(iso_cites.is_empty());
    }
}
