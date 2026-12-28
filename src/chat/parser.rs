//! Pure-Rust parser for `:emote:`, `:t_emote:`, `:t<N>_emote:`, `:s_emote:`, `:s<N>_emote:`,
//! `:tomato:`, `:confetti:`, `:fah:`, and plain `FAHHHH+` shouts.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Inline {
        emote_id: usize,
        name: String,
    },
    Think {
        worm_slot: Option<u32>,
        emote_id: usize,
        name: String,
    },
    Spam {
        worm_slot: Option<u32>,
        emote_id: usize,
        name: String,
    },
    Tomato {
        worm_slot: Option<u32>,
        emote_id: usize,
    },
    Confetti {
        emote_id: usize,
    },
    Fah {
        emote_id: usize,
    },
}

impl TokenKind {
    pub fn emote_id(&self) -> usize {
        match *self {
            TokenKind::Inline { emote_id, .. }
            | TokenKind::Think { emote_id, .. }
            | TokenKind::Spam { emote_id, .. }
            | TokenKind::Tomato { emote_id, .. }
            | TokenKind::Confetti { emote_id }
            | TokenKind::Fah { emote_id } => emote_id,
        }
    }

    pub fn use_mini_bubble(&self) -> bool {
        false
    }

    /// Number of consecutive inline emote icons rendered in chat for this token.
    /// Spam tokens (other than `:s_tomato:`) render 3 copies of the chosen emote.
    pub fn chat_repeat_count(&self) -> usize {
        match self {
            TokenKind::Spam { name, .. } if name != "tomato" => 3,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedToken {
    pub start: usize, // byte offset in input (inclusive of leading ':')
    pub end: usize,   // byte offset in input (exclusive, past trailing ':')
    pub kind: TokenKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatPlaceholder {
    /// Byte offset inside the substituted string where spaces begin.
    pub byte_offset: usize,
    /// Number of spaces inserted as placeholder.
    pub space_count: usize,
    /// Emote id in the registry.
    pub emote_id: usize,
    /// Render inside a mini thinking bubble in chat (for `:t_emote:` / `:t<N>_emote:`).
    pub mini_bubble: bool,
}

/// Resolve `:name:` tokens using a caller-supplied lookup `resolve(emote_name) -> Option<usize>`.
pub fn parse_tokens(input: &str, resolve: impl Fn(&str) -> Option<usize>) -> Vec<ParsedToken> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b':' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
            j += 1;
        }
        if j > i + 1 && j < bytes.len() && bytes[j] == b':' {
            let inner = &input[i + 1..j];
            if let Some(kind) = classify_token(inner, &resolve) {
                tokens.push(ParsedToken {
                    start: i,
                    end: j + 1,
                    kind,
                });
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    tokens
}

fn classify_token(inner: &str, resolve: &impl Fn(&str) -> Option<usize>) -> Option<TokenKind> {
    let lower = inner.to_ascii_lowercase();

    // :t_<name>: or :t<1-8>_<name>:
    if let Some(rest) = lower.strip_prefix('t') {
        if let Some(name) = rest.strip_prefix('_') {
            if let Some(emote_id) = resolve(name) {
                return Some(TokenKind::Think {
                    worm_slot: None,
                    emote_id,
                    name: name.to_string(),
                });
            }
        } else if let Some(after_digit) = rest.strip_prefix(|c: char| ('1'..='8').contains(&c)) {
            if let Some(name) = after_digit.strip_prefix('_') {
                let slot = rest.as_bytes()[0] - b'0';
                if let Some(emote_id) = resolve(name) {
                    return Some(TokenKind::Think {
                        worm_slot: Some(slot as u32),
                        emote_id,
                        name: name.to_string(),
                    });
                }
            }
        }
    }

    // :s_<name>: or :s<1-8>_<name>:
    if let Some(rest) = lower.strip_prefix('s') {
        if let Some(name) = rest.strip_prefix('_') {
            if let Some(emote_id) = resolve(name) {
                return Some(TokenKind::Spam {
                    worm_slot: None,
                    emote_id,
                    name: name.to_string(),
                });
            }
        } else if let Some(after_digit) = rest.strip_prefix(|c: char| ('1'..='8').contains(&c)) {
            if let Some(name) = after_digit.strip_prefix('_') {
                let slot = rest.as_bytes()[0] - b'0';
                if let Some(emote_id) = resolve(name) {
                    return Some(TokenKind::Spam {
                        worm_slot: Some(slot as u32),
                        emote_id,
                        name: name.to_string(),
                    });
                }
            }
        }
    }

    // :tomato: or :tomato1:..:tomato8:
    if let Some(rest) = lower.strip_prefix("tomato") {
        if rest.is_empty() {
            return resolve("tomato").map(|emote_id| TokenKind::Tomato {
                worm_slot: None,
                emote_id,
            });
        }
        if rest.len() == 1 && (b'1'..=b'8').contains(&rest.as_bytes()[0]) {
            let slot = (rest.as_bytes()[0] - b'0') as u32;
            return resolve("tomato").map(|emote_id| TokenKind::Tomato {
                worm_slot: Some(slot),
                emote_id,
            });
        }
    }

    match lower.as_str() {
        "confetti" => resolve("confetti").map(|emote_id| TokenKind::Confetti { emote_id }),
        "fah" | "fahh" | "fahhh" => resolve("fah").map(|emote_id| TokenKind::Fah { emote_id }),
        _ => resolve(&lower).map(|emote_id| TokenKind::Inline {
            emote_id,
            name: lower,
        }),
    }
}

/// Detect plain dramatic shout like "FAHHHHH" / "fahhhhh!" anywhere as a word.
pub fn contains_fah_shout(input: &str) -> bool {
    for word in input.split(|c: char| !c.is_ascii_alphabetic()) {
        let up = word.to_ascii_uppercase();
        if let Some(rest) = up.strip_prefix("FA") {
            if rest.len() >= 4 && rest.bytes().all(|b| b == b'H') {
                return true;
            }
        }
    }
    false
}

/// Replace recognized tokens with pixel-matched space runs so WA lays out, wraps,
/// and scrolls the chat log identically while reserving exact space for our icons.
pub fn build_substituted_line(
    input: &str,
    tokens: &[ParsedToken],
    space_width: i32,
    icon_width: i32,
) -> (String, Vec<ChatPlaceholder>) {
    let sw = space_width.max(1);
    let spaces_needed = ((icon_width + sw - 1) / sw).clamp(2, 8) as usize;
    let mut out = String::with_capacity(input.len() + tokens.len() * spaces_needed);
    let mut placeholders = Vec::with_capacity(tokens.len());
    let mut cursor = 0usize;

    for tok in tokens {
        if tok.start < cursor || tok.end > input.len() {
            continue;
        }
        out.push_str(&input[cursor..tok.start]);
        let repeats = tok.kind.chat_repeat_count();
        for _ in 0..repeats {
            let byte_offset = out.len();
            for _ in 0..spaces_needed {
                out.push(' ');
            }
            placeholders.push(ChatPlaceholder {
                byte_offset,
                space_count: spaces_needed,
                emote_id: tok.kind.emote_id(),
                mini_bubble: tok.kind.use_mini_bubble(),
            });
        }
        cursor = tok.end;
    }
    out.push_str(&input[cursor..]);
    (out, placeholders)
}

/// Extract an active `:prefix` being typed at the end of WA's chat edit buffer
/// for the live autocomplete bar. Returns `(mode_prefix, emote_prefix)`.
/// Example: `"lol :t2_tr"` -> `Some((":t2_", "tr"))`.
pub fn parse_autocomplete_tail(input: &str) -> Option<(String, String)> {
    let colon = input.rfind(':')?;
    let tail = &input[colon + 1..];
    if tail.is_empty() || tail.len() > 24 {
        return None;
    }
    // Must not already contain spaces or non-token characters.
    if !tail.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let lower = tail.to_ascii_lowercase();
    for lead in ['t', 's'] {
        if let Some(rest) = lower.strip_prefix(lead) {
            if let Some(prefix) = rest.strip_prefix('_') {
                return Some((format!(":{lead}_"), prefix.to_string()));
            }
            if let Some(after_digit) = rest.strip_prefix(|c: char| ('1'..='8').contains(&c)) {
                if let Some(prefix) = after_digit.strip_prefix('_') {
                    let digit = rest.as_bytes()[0] as char;
                    return Some((format!(":{lead}{digit}_"), prefix.to_string()));
                }
            }
        }
    }
    Some((":".to_string(), lower))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_resolve(name: &str) -> Option<usize> {
        match name {
            "trollface" => Some(0),
            "eyes" => Some(1),
            "tiki" => Some(2),
            "tomato" => Some(3),
            "confetti" => Some(4),
            "fah" => Some(5),
            _ => None,
        }
    }

    #[test]
    fn parses_all_token_variants_and_preserves_unknown() {
        let line = "hi :TROLLFACE: :t_eyes: :t3_tiki: :s_trollface: :s5_eyes: :tomato: :tomato2: :confetti: :fahh: :unknown:";
        let toks = parse_tokens(line, fake_resolve);
        assert_eq!(toks.len(), 9);
        assert_eq!(toks[0].kind, TokenKind::Inline { emote_id: 0, name: "trollface".into() });
        assert_eq!(toks[1].kind, TokenKind::Think { worm_slot: None, emote_id: 1, name: "eyes".into() });
        assert_eq!(toks[2].kind, TokenKind::Think { worm_slot: Some(3), emote_id: 2, name: "tiki".into() });
        assert_eq!(toks[3].kind, TokenKind::Spam { worm_slot: None, emote_id: 0, name: "trollface".into() });
        assert_eq!(toks[4].kind, TokenKind::Spam { worm_slot: Some(5), emote_id: 1, name: "eyes".into() });
        assert_eq!(toks[5].kind, TokenKind::Tomato { worm_slot: None, emote_id: 3 });
        assert_eq!(toks[6].kind, TokenKind::Tomato { worm_slot: Some(2), emote_id: 3 });
        assert_eq!(toks[7].kind, TokenKind::Confetti { emote_id: 4 });
        assert_eq!(toks[8].kind, TokenKind::Fah { emote_id: 5 });
    }

    #[test]
    fn builds_space_substituted_line_and_offsets() {
        let line = "A :t_trollface: B :tomato:!";
        let toks = parse_tokens(line, fake_resolve);
        let (sub, ph) = build_substituted_line(line, &toks, 4, 16);
        assert_eq!(sub, "A      B     !");
        assert_eq!(ph.len(), 2);
        assert_eq!(ph[0].byte_offset, 2);
        assert_eq!(ph[0].space_count, 4);
        assert!(!ph[0].mini_bubble); // :t_ renders the full emote in chat
        assert_eq!(ph[1].byte_offset, 9);
        assert!(!ph[1].mini_bubble);

        // :s_eyes: renders 3 consecutive emotes in chat
        let spam = ":s_eyes:";
        let stoks = parse_tokens(spam, fake_resolve);
        let (ssub, sph) = build_substituted_line(spam, &stoks, 4, 16);
        assert_eq!(ssub.len(), 12);
        assert_eq!(sph.len(), 3);
        assert_eq!((sph[0].byte_offset, sph[1].byte_offset, sph[2].byte_offset), (0, 4, 8));
        assert!(sph.iter().all(|p| p.emote_id == 1 && !p.mini_bubble));
    }

    #[test]
    fn detects_fah_shout_and_autocomplete_tail() {
        assert!(contains_fah_shout("bro FAHHHHHH!!"));
        assert!(contains_fah_shout("fahhhh"));
        assert!(!contains_fah_shout("far away"));
        assert_eq!(parse_autocomplete_tail("gg :tr"), Some((":".into(), "tr".into())));
        assert_eq!(parse_autocomplete_tail("yo :t2_ey"), Some((":t2_".into(), "ey".into())));
        assert_eq!(parse_autocomplete_tail("yo :s_"), Some((":s_".into(), "".into())));
        assert_eq!(parse_autocomplete_tail("done :eyes: hi"), None);
    }
}
