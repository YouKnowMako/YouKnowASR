const UNIVERSAL_FILLER_WORDS: &[&str] = &[
    "uh", "uhm", "umm", "uhh", "uhhh", "ehh", "ehm", "ahm", "hmm", "hm", "mmm", "хм", "ммм",
];

fn gated_filler_words(language: &str) -> &'static [&'static str] {
    let base = language
        .split(|c| c == '-' || c == '_')
        .next()
        .unwrap_or(language)
        .to_ascii_lowercase();
    match base.as_str() {
        "en" => &["um", "ah", "eh"],
        "de" => &["äh", "ähm"],
        "fr" => &["euh"],
        _ => &[],
    }
}

fn is_filler(token: &str, fillers: &[String]) -> bool {
    let core = token
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    !core.is_empty() && fillers.iter().any(|f| f == &core)
}

fn opens_sentence(text: &str) -> bool {
    text.trim_end()
        .chars()
        .next_back()
        .is_none_or(|c| matches!(c, '.' | '!' | '?' | '…'))
}

fn push_with_capital(out: &mut String, segment: &str, capital_owed: &mut bool) {
    if *capital_owed {
        if let Some((index, first)) = segment.char_indices().find(|(_, c)| c.is_alphanumeric()) {
            *capital_owed = false;
            out.push_str(&segment[..index]);
            out.extend(first.to_uppercase());
            out.push_str(&segment[index + first.len_utf8()..]);
            return;
        }
    }
    out.push_str(segment);
}

pub fn remove_filler_words(
    text: &str,
    language: &str,
    enabled: bool,
    custom: &Option<Vec<String>>,
) -> String {
    if !enabled {
        return text.to_string();
    }
    let mut fillers: Vec<String> = match custom {
        Some(words) => words.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect(),
        None => UNIVERSAL_FILLER_WORDS
            .iter()
            .chain(gated_filler_words(language).iter())
            .map(|w| w.to_string())
            .collect(),
    };
    fillers.sort();
    fillers.dedup();
    if fillers.is_empty() {
        return text.to_string();
    }

    let mut out = String::with_capacity(text.len());
    let mut capital_owed = false;
    let mut pending_space = false;
    for token in text.split_whitespace() {
        if is_filler(token, &fillers) {
            if token.starts_with(char::is_uppercase) && opens_sentence(&out) {
                capital_owed = true;
            }
            pending_space = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            if pending_space || !out.ends_with(' ') {
                out.push(' ');
            }
        }
        pending_space = false;
        push_with_capital(&mut out, token, &mut capital_owed);
    }
    out
}

fn collapse_stutters(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return String::new();
    }
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        let lower = word.to_lowercase();
        if lower.chars().all(|c| c.is_alphabetic()) {
            let mut count = 1;
            while i + count < words.len() && words[i + count].to_lowercase() == lower {
                count += 1;
            }
            out.push(word);
            i += if count >= 3 { count } else { 1 };
        } else {
            out.push(word);
            i += 1;
        }
    }
    out.join(" ")
}

pub fn normalize_transcription_output(text: &str) -> String {
    let mut result = collapse_stutters(text);
    while result.contains("  ") {
        result = result.replace("  ", " ");
    }
    result.trim().to_string()
}

pub fn clean_transcript(
    text: &str,
    language: &str,
    filler_enabled: bool,
    custom_fillers: &Option<Vec<String>>,
) -> String {
    let without_fillers = remove_filler_words(text, language, filler_enabled, custom_fillers);
    normalize_transcription_output(&without_fillers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_universal_and_language_fillers() {
        assert_eq!(
            clean_transcript("Um, so I think uh we should go", "en", true, &None),
            "So I think we should go"
        );
        assert_eq!(
            clean_transcript("hmm this is good", "en", true, &None),
            "this is good"
        );
        assert_eq!(
            clean_transcript("um isso é bom", "pt", true, &None),
            "um isso é bom"
        );
    }

    #[test]
    fn collapses_stutters_and_spaces() {
        assert_eq!(normalize_transcription_output("I   I I I think"), "I think");
        assert_eq!(normalize_transcription_output("wh wh wh wh"), "wh");
    }

    #[test]
    fn disabled_keeps_text() {
        assert_eq!(
            clean_transcript("uh hello", "en", false, &None),
            "uh hello"
        );
    }
}
