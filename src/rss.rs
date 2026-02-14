//! Minimal RSS/XML parser.
//!
//! Extracts feed items from RSS 2.0 XML. No external XML crate.
//! Handles: <channel>, <item>, <title>, <description>, <link>, <pubDate>

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;

/// An RSS feed.
#[derive(Debug, Clone)]
pub struct Feed {
    pub title: String,
    pub description: String,
    pub items: Vec<Item>,
}

/// A single feed item.
#[derive(Debug, Clone)]
pub struct Item {
    pub title: String,
    pub description: String,
    pub link: String,
    pub pub_date: String,
}

/// Extract text between <tag> and </tag>.
fn extract_tag(xml: &str, tag: &str) -> Option<String> {
    let open = alloc::format!("<{}", tag);
    let close = alloc::format!("</{}>", tag);

    if let Some(start_pos) = xml.find(&open) {
        // Find end of opening tag (skip attributes)
        let after_tag = &xml[start_pos + open.len()..];
        let content_start = after_tag.find('>')? + 1;
        let content = &after_tag[content_start..];

        if let Some(end_pos) = content.find(&close) {
            let text = &content[..end_pos];
            // Strip CDATA if present
            let text = if text.starts_with("<![CDATA[") && text.ends_with("]]>") {
                &text[9..text.len()-3]
            } else {
                text
            };
            // Basic HTML entity decoding
            let decoded = decode_entities(text);
            return Some(decoded);
        }
    }
    None
}

/// Decode basic HTML/XML entities.
fn decode_entities(s: &str) -> String {
    let mut result = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let rest: String = chars[i..].iter().collect();
            if rest.starts_with("&amp;") {
                result.push('&'); i += 5;
            } else if rest.starts_with("&lt;") {
                result.push('<'); i += 4;
            } else if rest.starts_with("&gt;") {
                result.push('>'); i += 4;
            } else if rest.starts_with("&quot;") {
                result.push('"'); i += 6;
            } else if rest.starts_with("&apos;") {
                result.push('\''); i += 6;
            } else {
                result.push('&'); i += 1;
            }
        } else {
            result.push(chars[i]); i += 1;
        }
    }
    result
}

/// Strip HTML tags from text.
fn strip_html(s: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => result.push(c),
            _ => {}
        }
    }
    result
}

/// Find all occurrences of a substring and return start positions.
fn find_all_positions(haystack: &str, needle: &str) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        positions.push(start + pos);
        start = start + pos + needle.len();
    }
    positions
}

/// Parse RSS 2.0 XML into a Feed.
pub fn parse(xml: &str) -> Result<Feed, String> {
    let title = extract_tag(xml, "title").unwrap_or_else(|| String::from("Untitled Feed"));
    let description = extract_tag(xml, "description").unwrap_or_default();

    let mut items = Vec::new();

    // Find all <item> blocks
    let item_starts = find_all_positions(xml, "<item");
    let item_ends = find_all_positions(xml, "</item>");

    let count = item_starts.len().min(item_ends.len());
    for i in 0..count {
        let block = &xml[item_starts[i]..item_ends[i]];
        let item_title = extract_tag(block, "title").unwrap_or_else(|| String::from("Untitled"));
        let item_desc = extract_tag(block, "description")
            .map(|d| strip_html(&d))
            .unwrap_or_default();
        let item_link = extract_tag(block, "link").unwrap_or_default();
        let item_date = extract_tag(block, "pubDate").unwrap_or_default();

        items.push(Item {
            title: item_title,
            description: item_desc,
            link: item_link,
            pub_date: item_date,
        });
    }

    if items.is_empty() && !xml.contains("<item") {
        return Err(String::from("No <item> elements found"));
    }

    Ok(Feed { title, description, items })
}

/// Sample RSS feeds for testing.
pub const SAMPLE_FEEDS: &[(&str, &str)] = &[
    ("Tech News", r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Tech Daily</title><description>Latest tech news</description><item><title>Precursor Gets New Apps</title><description>The open-source secure handheld now has 30+ community apps</description><pubDate>Thu, 13 Feb 2026</pubDate></item><item><title>RISC-V Adoption Grows</title><description>Major chip makers announce new RISC-V designs for 2026</description><pubDate>Wed, 12 Feb 2026</pubDate></item><item><title>Rust Hits 2.0</title><description>The Rust programming language reaches its 2.0 milestone</description><pubDate>Tue, 11 Feb 2026</pubDate></item></channel></rss>"#),
    ("Science", r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Science Brief</title><description>Science headlines</description><item><title>New Element Synthesized</title><description>Researchers at CERN create element 120 in laboratory conditions</description><pubDate>Thu, 13 Feb 2026</pubDate></item><item><title>Mars Sample Return</title><description>NASA confirms Mars rock samples will arrive on Earth in 2027</description><pubDate>Wed, 12 Feb 2026</pubDate></item></channel></rss>"#),
    ("Security", r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Security Watch</title><description>Cybersecurity updates</description><item><title>Open Hardware Movement</title><description>Auditable hardware gains traction in enterprise security</description><pubDate>Thu, 13 Feb 2026</pubDate></item><item><title>Post-Quantum Standards</title><description>NIST finalizes ML-KEM and ML-DSA standards</description><pubDate>Tue, 11 Feb 2026</pubDate></item></channel></rss>"#),
];
