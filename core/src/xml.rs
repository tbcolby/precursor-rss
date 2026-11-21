//! Forward-only XML tokenizer for the subset feeds use.
//!
//! Handles start/end/self-closing tags with quoted attributes (a `>` inside a
//! quoted value doesn't end the tag), text, CDATA, comments, processing
//! instructions and DOCTYPE (skipped). It does not validate. Malformed input
//! degrades instead of failing: a `<` that doesn't start a tag is text, and
//! markup cut off by the end of input ends the token stream (a truncated
//! CDATA section keeps what it has).
//!
//! Every index comes from `str::find`/`strip_prefix` on ASCII delimiters, so
//! slices always fall on character boundaries.

use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token<'a> {
    /// `<name attrs>`; `attrs` is the raw text between the name and `>` or `/>`.
    Start { name: &'a str, attrs: &'a str, self_closing: bool },
    End { name: &'a str },
    /// Character data, entities not decoded.
    Text(&'a str),
    /// CDATA content, taken literally.
    CData(&'a str),
}

pub struct Tokenizer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(src: &'a str) -> Self { Tokenizer { src, pos: 0 } }

    /// True once the whole input is consumed.
    pub fn at_end(&self) -> bool { self.pos >= self.src.len() }
}

fn is_name_start(c: char) -> bool { c.is_alphabetic() || c == '_' || c == ':' }

fn is_name_char(c: char) -> bool { c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.') }

impl<'a> Iterator for Tokenizer<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            let rest = &self.src[self.pos..];
            if rest.is_empty() {
                return None;
            }
            if !rest.starts_with('<') {
                // Text up to the next '<' (which may itself turn out to be text).
                let end = rest.find('<').unwrap_or(rest.len());
                self.pos += end;
                return Some(Token::Text(&rest[..end]));
            }
            if let Some(body) = rest.strip_prefix("<!--") {
                match body.find("-->") {
                    Some(i) => self.pos += 4 + i + 3,
                    None => self.pos = self.src.len(),
                }
                continue;
            }
            if let Some(body) = rest.strip_prefix("<![CDATA[") {
                return match body.find("]]>") {
                    Some(i) => {
                        self.pos += 9 + i + 3;
                        Some(Token::CData(&body[..i]))
                    }
                    None => {
                        self.pos = self.src.len();
                        Some(Token::CData(body))
                    }
                };
            }
            if rest.starts_with("<?") {
                match rest.find("?>") {
                    Some(i) => self.pos += i + 2,
                    None => self.pos = self.src.len(),
                }
                continue;
            }
            if rest.starts_with("<!") {
                // DOCTYPE and friends. An internal subset ends with "]>".
                let end = if rest.contains('[') { rest.find("]>").map(|i| i + 2) } else { rest.find('>').map(|i| i + 1) };
                self.pos += end.unwrap_or(rest.len());
                continue;
            }
            if let Some(body) = rest.strip_prefix("</") {
                let Some(close) = body.find('>') else {
                    self.pos = self.src.len();
                    return None;
                };
                let name = body[..close].trim();
                self.pos += 2 + close + 1;
                if name.is_empty() {
                    continue;
                }
                return Some(Token::End { name });
            }
            // Start tag?
            let body = &rest[1..];
            if !body.chars().next().is_some_and(is_name_start) {
                // A stray '<' ("a < b"): ordinary text up to the next '<'.
                let end = body.find('<').map_or(rest.len(), |i| i + 1);
                self.pos += end;
                return Some(Token::Text(&rest[..end]));
            }
            let name_end = body.find(|c: char| !is_name_char(c)).unwrap_or(body.len());
            let name = &body[..name_end];
            // Find the closing '>' outside quotes.
            let mut quote: Option<char> = None;
            let mut close = None;
            for (i, c) in body[name_end..].char_indices() {
                match (quote, c) {
                    (Some(q), c) if c == q => quote = None,
                    (Some(_), _) => {}
                    (None, '"' | '\'') => quote = Some(c),
                    (None, '>') => {
                        close = Some(name_end + i);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(close) = close else {
                // Tag cut off by the end of input.
                self.pos = self.src.len();
                return None;
            };
            let mut attrs = body[name_end..close].trim();
            let self_closing = attrs.ends_with('/');
            if self_closing {
                attrs = attrs[..attrs.len() - 1].trim_end();
            }
            self.pos += 1 + close + 1;
            return Some(Token::Start { name, attrs, self_closing });
        }
    }
}

/// Value of attribute `key` in a raw attribute string, entities decoded.
pub fn attr(attrs: &str, key: &str) -> Option<String> {
    let mut rest = attrs;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return None;
        }
        let name_end = rest.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(rest.len());
        let name = &rest[..name_end];
        rest = rest[name_end..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            // Attribute without a value; keep scanning.
            continue;
        };
        let after_eq = after_eq.trim_start();
        let (value, tail) = match after_eq.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let inner = &after_eq[1..];
                match inner.find(q) {
                    Some(i) => (&inner[..i], &inner[i + 1..]),
                    None => (inner, ""),
                }
            }
            Some(_) => {
                let end = after_eq.find(char::is_whitespace).unwrap_or(after_eq.len());
                (&after_eq[..end], &after_eq[end..])
            }
            None => ("", ""),
        };
        if name == key {
            return Some(decode_entities(value).into_owned());
        }
        rest = tail;
    }
}

/// Decode XML/HTML character references and a few common named entities.
/// Unknown or malformed references are left as written.
pub fn decode_entities(s: &str) -> Cow<'_, str> {
    if !s.contains('&') {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let Some(amp) = rest.find('&') else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        // A reference is at most ~10 chars long: look no further (keeps this linear).
        let semi = after.char_indices().take(12).find(|&(_, c)| c == ';').map(|(j, _)| j);
        match semi.and_then(|j| entity(&after[..j]).map(|r| (j, r))) {
            Some((j, r)) => {
                out.push_str(&r);
                i += amp + 1 + j + 1;
            }
            None => {
                out.push('&');
                i += amp + 1;
            }
        }
    }
    Cow::Owned(out)
}

fn entity(name: &str) -> Option<String> {
    let named = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "ndash" => "\u{2013}",
        "mdash" => "\u{2014}",
        "hellip" => "\u{2026}",
        "lsquo" => "\u{2018}",
        "rsquo" => "\u{2019}",
        "ldquo" => "\u{201c}",
        "rdquo" => "\u{201d}",
        "copy" => "\u{a9}",
        "reg" => "\u{ae}",
        "trade" => "\u{2122}",
        "euro" => "\u{20ac}",
        "middot" => "\u{b7}",
        "bull" => "\u{2022}",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_string());
    }
    let num = name.strip_prefix('#')?;
    let code = match num.strip_prefix(['x', 'X']) {
        Some(h) if !h.is_empty() && h.len() <= 6 => u32::from_str_radix(h, 16).ok()?,
        Some(_) => return None,
        None if !num.is_empty() && num.len() <= 7 => num.parse::<u32>().ok()?,
        None => return None,
    };
    // NUL and surrogates are not valid text.
    Some(char::from_u32(code).filter(|&c| c != '\0').unwrap_or('\u{fffd}').to_string())
}

#[cfg(test)]
mod tests;
