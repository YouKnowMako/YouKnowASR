//! Custom vocabulary: whole-word, case-insensitive "sounds like" corrections
//! ported from Hex's `dictation::vocabulary`. Each listed spelling is replaced
//! by its term, while every term is protected so a spelling inside its own term
//! cannot rewrite it or change its casing.

use crate::settings::VocabularyEntry;

#[derive(Clone)]
struct Rule {
    /// Lowercased characters to match.
    pattern: Vec<char>,
    /// How many original characters this pattern covers.
    char_len: usize,
    /// Replacement when this rule wins; `None` means "write back unchanged".
    replacement: Option<String>,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn spelling_is_usable(spelling: &str) -> bool {
    spelling
        .chars()
        .filter(|c| !c.is_ascii() || c.is_ascii_alphanumeric())
        .count()
        >= 2
}

fn lower_chars(s: &str) -> Vec<char> {
    s.chars().flat_map(|c| c.to_lowercase()).collect()
}

fn trim_ascii_ws(s: &str) -> &str {
    s.trim()
}

/// Applies every entry's "sounds like" spellings to `text`.
pub fn apply(text: &str, entries: &[VocabularyEntry]) -> String {
    if entries.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let mut rules: Vec<Rule> = Vec::new();
    let mut protected: Vec<&str> = Vec::new();
    for entry in entries {
        let term = trim_ascii_ws(&entry.term);
        if term.is_empty() {
            continue;
        }
        protected.push(term);
        let term_lower = lower_chars(term);
        for spelling in &entry.sounds_like {
            let spelling = trim_ascii_ws(spelling);
            if spelling.is_empty() || !spelling_is_usable(spelling) {
                continue;
            }
            let pattern = lower_chars(spelling);
            if pattern == term_lower {
                continue;
            }
            rules.push(Rule {
                pattern,
                char_len: spelling.chars().count(),
                replacement: Some(term.to_string()),
            });
        }
    }
    if rules.is_empty() {
        return text.to_string();
    }
    for term in &protected {
        rules.push(Rule {
            pattern: lower_chars(term),
            char_len: term.chars().count(),
            replacement: None,
        });
    }
    // Longest patterns first so multi-word spellings win over their parts.
    rules.sort_by(|a, b| b.pattern.len().cmp(&a.pattern.len()));

    let chars: Vec<char> = text.chars().collect();
    let per_char: Vec<Vec<char>> = text.chars().map(|c| c.to_lowercase().collect()).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        let boundary_before = i == 0 || !is_word_char(chars[i - 1]);
        let mut matched: Option<&Rule> = None;
        if boundary_before {
            'rules: for rule in &rules {
                let plen = rule.char_len;
                if i + plen > chars.len() {
                    continue;
                }
                let boundary_after = i + plen == chars.len() || !is_word_char(chars[i + plen]);
                if !boundary_after {
                    continue;
                }
                let mut pi = 0usize;
                for ci in i..i + plen {
                    let lc = &per_char[ci];
                    let end = pi + lc.len();
                    if lc.is_empty() || end > rule.pattern.len() || rule.pattern[pi..end] != lc[..] {
                        continue 'rules;
                    }
                    pi = end;
                }
                if pi == rule.pattern.len() {
                    matched = Some(rule);
                    break;
                }
            }
        }
        if let Some(rule) = matched {
            let plen = rule.char_len;
            match &rule.replacement {
                Some(term) => out.push_str(term),
                None => {
                    for c in &chars[i..i + plen] {
                        out.push(*c);
                    }
                }
            }
            i += plen;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(term: &str, sounds_like: &[&str]) -> VocabularyEntry {
        VocabularyEntry {
            term: term.to_string(),
            sounds_like: sounds_like.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn replaces_whole_words_case_insensitively() {
        let entries = vec![entry("YouKnowNet", &["Uno net"])];
        assert_eq!(
            apply("I opened Uno Net today, uno net.", &entries),
            "I opened YouKnowNet today, YouKnowNet."
        );
    }

    #[test]
    fn protects_terms_from_their_own_spellings() {
        let entries = vec![entry("Next.js", &["next"])];
        assert_eq!(apply("next Next.js", &entries), "Next.js Next.js");
    }

    #[test]
    fn ignores_short_spellings() {
        let entries = vec![entry("Lumen", &["a"])];
        assert_eq!(apply("a lumen", &entries), "a lumen");
    }
}
