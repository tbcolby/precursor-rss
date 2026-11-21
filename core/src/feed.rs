//! Feed extraction (RSS 2.0, RSS 1.0 items, Atom) on top of the tokenizer.
//!
//! The channel's own title, description and link are taken from the elements
//! directly under `channel` (or `feed`), so an `<image><title>` can't be
//! mistaken for the feed title. Item fields come from the elements directly
//! under `item` (or `entry`). Items can't nest: a new `<item>` while one is
//! open ends the open one, and an item still open at the end of input is kept
//! and the feed is flagged as truncated.
//!
//! Descriptions are treated as HTML after XML decoding: tags are dropped
//! (`<br>`, `</p>` become line breaks) and HTML entities decoded. Titles are
//! plain text. Nothing here panics on any input; sizes are capped.

use std::fmt;

use crate::xml::{self, Token, Tokenizer};

/// Items kept per feed.
pub const MAX_ITEMS: usize = 100;
const MAX_DEPTH: usize = 128;
const MAX_TITLE: usize = 200;
const MAX_LINK: usize = 500;
const MAX_DESC: usize = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Rss,
    Atom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    pub description: String,
    pub link: String,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    pub format: Format,
    pub title: String,
    pub description: String,
    pub link: String,
    pub items: Vec<Item>,
    /// The input ended inside the feed (an element was still open).
    pub truncated_input: bool,
    /// More than [`MAX_ITEMS`] items were present; the rest were dropped.
    pub items_capped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    /// No `<rss>`, `<rdf:RDF>` or `<feed>` element, and no `<item>`/`<entry>`.
    NotAFeed,
    TooDeep,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => write!(f, "Nothing to parse"),
            ParseError::NotAFeed => write!(f, "Not an RSS or Atom feed: no <rss>, <feed> or <item> found"),
            ParseError::TooDeep => write!(f, "XML nested too deeply"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Title,
    Link,
    Desc,
    Date,
}

fn field_of(name: &str, in_item: bool) -> Option<Field> {
    match name {
        "title" => Some(Field::Title),
        "link" => Some(Field::Link),
        "description" | "summary" | "content" | "content:encoded" => Some(Field::Desc),
        "pubDate" | "published" | "updated" | "dc:date" if in_item => Some(Field::Date),
        "subtitle" if !in_item => Some(Field::Desc),
        _ => None,
    }
}

#[derive(Default)]
struct Draft {
    title: String,
    link: String,
    /// Raw description text, already XML-decoded (CDATA taken literally).
    desc: String,
    date: String,
    /// An Atom `<link href>` seen (preferred over text links).
    href: Option<String>,
}

impl Draft {
    fn field(&mut self, f: Field) -> &mut String {
        match f {
            Field::Title => &mut self.title,
            Field::Link => &mut self.link,
            Field::Desc => &mut self.desc,
            Field::Date => &mut self.date,
        }
    }
}

/// Parse a feed from text. Never panics.
pub fn parse(src: &str) -> Result<Feed, ParseError> {
    if src.trim().is_empty() {
        return Err(ParseError::Empty);
    }
    let mut format = None;
    let mut stack: Vec<&str> = Vec::new();
    let mut channel = Draft::default();
    let mut item: Option<Draft> = None;
    // The field being collected and the stack depth of its element.
    let mut collecting: Option<(Field, usize)> = None;
    let mut items: Vec<Item> = Vec::new();
    let mut capped = false;
    let mut saw_item = false;

    let finish = |d: Draft, items: &mut Vec<Item>, capped: &mut bool| {
        if items.len() >= MAX_ITEMS {
            *capped = true;
            return;
        }
        let link = d.href.unwrap_or(d.link);
        items.push(Item {
            title: if d.title.trim().is_empty() { "(untitled)".into() } else { plain(&d.title, MAX_TITLE) },
            description: html_to_text(&d.desc, MAX_DESC),
            link: plain(&link, MAX_LINK),
            date: plain(&d.date, MAX_TITLE),
        });
    };

    for tok in Tokenizer::new(src) {
        match tok {
            Token::Start { name, attrs, self_closing } => {
                if format.is_none() {
                    match name {
                        "rss" | "rdf:RDF" | "RDF" => format = Some(Format::Rss),
                        "feed" => format = Some(Format::Atom),
                        _ => {}
                    }
                }
                if name == "item" || name == "entry" {
                    saw_item = true;
                    if let Some(open) = item.take() {
                        finish(open, &mut items, &mut capped);
                        // The unclosed item's elements are no longer open.
                        collecting = None;
                        while stack.last().is_some_and(|n| *n != "item" && *n != "entry") {
                            stack.pop();
                        }
                        stack.pop();
                    }
                    if format.is_none() {
                        format = Some(if name == "entry" { Format::Atom } else { Format::Rss });
                    }
                    if !self_closing {
                        if stack.len() >= MAX_DEPTH {
                            return Err(ParseError::TooDeep);
                        }
                        stack.push(name);
                        item = Some(Draft::default());
                    }
                    continue;
                }
                let parent = stack.last().copied();
                if name == "link" && xml::attr(attrs, "href").is_some() {
                    // Atom link: href on the element. Prefer rel=alternate (or no rel).
                    let rel = xml::attr(attrs, "rel");
                    if rel.as_deref().is_none_or(|r| r == "alternate") {
                        let href = xml::attr(attrs, "href");
                        match (&mut item, parent) {
                            (Some(d), Some("item" | "entry")) => d.href = d.href.take().or(href),
                            (None, Some("feed" | "channel")) if channel.href.is_none() => channel.href = href,
                            _ => {}
                        }
                    }
                }
                if !self_closing {
                    if stack.len() >= MAX_DEPTH {
                        return Err(ParseError::TooDeep);
                    }
                    let in_item = item.is_some();
                    if collecting.is_none() {
                        let direct = if in_item {
                            matches!(parent, Some("item" | "entry"))
                        } else {
                            matches!(parent, Some("channel" | "feed"))
                        };
                        if direct {
                            if let Some(f) = field_of(name, in_item) {
                                collecting = Some((f, stack.len() + 1));
                            }
                        }
                    }
                    stack.push(name);
                }
            }
            Token::End { name } => {
                // Close the nearest open element with this name; ignore strays.
                let Some(idx) = stack.iter().rposition(|n| *n == name) else { continue };
                let closed_depth = idx + 1;
                stack.truncate(idx);
                if collecting.is_some_and(|(_, d)| d >= closed_depth) {
                    collecting = None;
                }
                if (name == "item" || name == "entry") && item.is_some() {
                    if let Some(done) = item.take() {
                        finish(done, &mut items, &mut capped);
                    }
                    collecting = None;
                }
            }
            Token::Text(t) => {
                if let Some((f, _)) = collecting {
                    let target = match &mut item {
                        Some(d) => d.field(f),
                        None => channel.field(f),
                    };
                    cap_push(target, &xml::decode_entities(t));
                }
            }
            Token::CData(t) => {
                if let Some((f, _)) = collecting {
                    let target = match &mut item {
                        Some(d) => d.field(f),
                        None => channel.field(f),
                    };
                    cap_push(target, t);
                }
            }
        }
    }

    let truncated_input = !stack.is_empty();
    if let Some(open) = item.take() {
        finish(open, &mut items, &mut capped);
    }
    let Some(format) = format else {
        return Err(ParseError::NotAFeed);
    };
    if !saw_item && channel.title.is_empty() && channel.href.is_none() && channel.link.is_empty() {
        return Err(ParseError::NotAFeed);
    }
    let link = channel.href.clone().unwrap_or(channel.link.clone());
    Ok(Feed {
        format,
        title: if channel.title.trim().is_empty() { "(untitled feed)".into() } else { plain(&channel.title, MAX_TITLE) },
        description: html_to_text(&channel.desc, MAX_DESC),
        link: plain(&link, MAX_LINK),
        items,
        truncated_input,
        items_capped: capped,
    })
}

/// Append, but stop growing past what could ever be shown (keeps memory bounded).
fn cap_push(target: &mut String, s: &str) {
    const LIMIT: usize = 3 * MAX_DESC;
    if target.len() < LIMIT {
        target.push_str(s);
    }
}

/// Collapse whitespace to single spaces, trim, cut at `max` characters.
fn plain(s: &str, max: usize) -> String {
    let mut out = String::new();
    for w in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
        if out.chars().count() > max {
            break;
        }
    }
    cut(out, max)
}

fn cut(s: String, max: usize) -> String {
    if s.chars().count() <= max {
        s
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('\u{2026}');
        t
    }
}

/// Turn description markup into readable text: drop tags (block-level ones and
/// `<br>` become line breaks), decode entities, tidy whitespace. A `<` that
/// doesn't start a tag (`1 < 2`) is kept.
pub fn html_to_text(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max * 2));
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let starts_tag = after.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?');
        let close = if starts_tag { after.find('>') } else { None };
        match close {
            Some(j) => {
                let tag = after[..j].trim_start_matches('/').trim();
                let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
                if matches!(name.as_str(), "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote") {
                    out.push('\n');
                }
                rest = &after[j + 1..];
            }
            None => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    let decoded = xml::decode_entities(&out);
    // Tidy: collapse spaces inside lines, drop empty runs beyond one blank line.
    let mut lines: Vec<String> = Vec::new();
    let mut blank = 0;
    for line in decoded.split('\n') {
        let l = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() {
            blank += 1;
            if blank == 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            blank = 0;
            lines.push(l);
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    cut(lines.join("\n"), max)
}

#[cfg(test)]
mod tests;
