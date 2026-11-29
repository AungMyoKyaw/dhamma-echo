use std::cmp::Ordering;
use unicode_segmentation::UnicodeSegmentation;

pub fn normalize_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if matches!(ch, '\u{200B}' | '\u{FEFF}' | '\u{00AD}') {
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub fn normalized_or(raw: &str, fallback: &str) -> String {
    let cleaned = normalize_text(raw);
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

pub fn optional_normalized(raw: Option<String>) -> Option<String> {
    raw.map(|v| normalize_text(&v)).filter(|v| !v.is_empty())
}

fn to_ascii_digit(ch: char) -> Option<char> {
    if ch.is_ascii_digit() {
        Some(ch)
    } else if ('\u{1040}'..='\u{1049}').contains(&ch) {
        char::from_u32('0' as u32 + ((ch as u32) - 0x1040))
    } else {
        None
    }
}

#[derive(Debug, PartialEq, Eq)]
enum SortToken {
    Num(u128, usize),
    Text(String),
}

fn tokenize_natural(input: &str) -> Vec<SortToken> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if to_ascii_digit(ch).is_some() {
            let mut value: u128 = 0;
            let mut len = 0usize;
            while let Some(&dch) = chars.peek() {
                if let Some(ascii) = to_ascii_digit(dch) {
                    value = value
                        .saturating_mul(10)
                        .saturating_add((ascii as u32 - '0' as u32) as u128);
                    len += 1;
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(SortToken::Num(value, len));
        } else {
            let mut buf = String::new();
            while let Some(&tch) = chars.peek() {
                if to_ascii_digit(tch).is_some() {
                    break;
                }
                for lc in tch.to_lowercase() {
                    buf.push(lc);
                }
                chars.next();
            }
            tokens.push(SortToken::Text(buf));
        }
    }
    tokens
}

pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ta = tokenize_natural(a);
    let tb = tokenize_natural(b);
    for (left, right) in ta.iter().zip(tb.iter()) {
        let ord = match (left, right) {
            (SortToken::Num(av, al), SortToken::Num(bv, bl)) => av.cmp(bv).then_with(|| al.cmp(bl)),
            (SortToken::Text(at), SortToken::Text(bt)) => at.cmp(bt),
            (SortToken::Num(_, _), SortToken::Text(_)) => Ordering::Less,
            (SortToken::Text(_), SortToken::Num(_, _)) => Ordering::Greater,
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    ta.len().cmp(&tb.len()).then_with(|| a.cmp(b))
}

pub fn truncate_graphemes(input: &str, max_graphemes: usize) -> String {
    let graphemes: Vec<&str> = input.graphemes(true).collect();
    if graphemes.len() <= max_graphemes {
        return input.to_string();
    }
    let keep = max_graphemes.saturating_sub(1);
    let mut out = String::new();
    for g in graphemes.into_iter().take(keep) {
        out.push_str(g);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sorting_handles_ascii_and_myanmar_digits() {
        let mut items = vec!["Talk 10", "Talk 2", "Talk 1"];
        items.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(items, vec!["Talk 1", "Talk 2", "Talk 10"]);

        let mut mm = vec!["တရား ၁၀", "တရား ၂", "တရား ၁"];
        mm.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(mm, vec!["တရား ၁", "တရား ၂", "တရား ၁၀"]);
    }
}
