//! On-Device Private Longitudinal Memory Engine (strictly in volatile RAM).
//!
//! Indexes decrypted journal entries solely in memory while the vault is unlocked — NEVER writes
//! plaintext search indexes, embeddings, or theme caches to SQLite or disk.
//! Provides BM25-weighted semantic relatedness across years of notes, recurring theme extraction,
//! writing cadence, and bounded local-AI context windows for `127.0.0.1` models.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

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
        .filter(|r| r.trashed_at.is_none())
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
        .filter(|r| r.trashed_at.is_none())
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
}
