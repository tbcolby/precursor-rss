use super::*;

const RSS: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel>
<title>Daily</title><description>All the news</description><link>https://example.test/</link>
<image><title>Logo</title><url>https://example.test/l.png</url></image>
<item><title>First</title><link>https://example.test/1</link><description>Hello</description><pubDate>Thu, 13 Feb 2026</pubDate></item>
<item><title>Second</title><description><![CDATA[<p>Para <b>one</b></p><p>Para two &amp; more</p>]]></description></item>
</channel></rss>"#;

#[test]
fn parses_rss_with_channel_fields_from_the_right_place() {
    let f = parse(RSS).unwrap();
    assert_eq!(f.format, Format::Rss);
    assert_eq!(f.title, "Daily"); // not the <image> title
    assert_eq!(f.description, "All the news");
    assert_eq!(f.link, "https://example.test/");
    assert_eq!(f.items.len(), 2);
    assert_eq!(f.items[0].title, "First");
    assert_eq!(f.items[0].link, "https://example.test/1");
    assert_eq!(f.items[0].date, "Thu, 13 Feb 2026");
    assert_eq!(f.items[1].description, "Para one\n\nPara two & more");
    assert!(!f.truncated_input && !f.items_capped);
}

#[test]
fn channel_without_title_does_not_take_the_first_item_title() {
    let f = parse("<rss><channel><item><title>T</title></item></channel></rss>").unwrap();
    assert_eq!(f.title, "(untitled feed)");
    assert_eq!(f.items[0].title, "T");
}

#[test]
fn items_tag_is_not_an_item() {
    let f = parse("<rss><channel><title>C</title><items>x</items><item><title>A</title></item></channel></rss>").unwrap();
    assert_eq!(f.items.len(), 1);
}

#[test]
fn stray_close_tags_do_not_panic_or_pair_wrongly() {
    // The audit's crash: `</item><item>` paired offsets 7 > 0 and panicked.
    let f = parse("<rss></item><item><title>x</title></item></rss>").unwrap();
    assert_eq!(f.items.len(), 1);
    assert_eq!(f.items[0].title, "x");
    let f = parse("<rss><channel><title>t</title></item></item><item><title>y</title></item></channel></rss>").unwrap();
    assert_eq!(f.items.len(), 1);
    assert!(parse("</item><item>").is_ok());
}

#[test]
fn missing_close_tag_does_not_merge_items() {
    let f = parse("<rss><channel><title>t</title><item><title>A</title><item><title>B</title></item></channel></rss>").unwrap();
    let titles: Vec<&str> = f.items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, vec!["A", "B"]);
}

#[test]
fn unterminated_item_is_kept_and_flagged() {
    let f = parse("<rss><channel><title>t</title><item><title>A</title><description>half a desc").unwrap();
    assert_eq!(f.items.len(), 1);
    assert_eq!(f.items[0].title, "A");
    assert_eq!(f.items[0].description, "half a desc");
    assert!(f.truncated_input);
}

#[test]
fn cdata_is_literal_and_whitespace_around_it_is_fine() {
    let f = parse("<rss><channel><title>t</title><item><title> <![CDATA[ 1 &amp; 2 <b>x</b> ]]> </title></item></channel></rss>").unwrap();
    // Titles are plain text: CDATA content taken literally, whitespace collapsed.
    assert_eq!(f.items[0].title, "1 &amp; 2 <b>x</b>");
    // Audit case: ` <![CDATA[<p>Hello</p> 1 > 0]]> ` lost text and left `]]`.
    let f = parse("<rss><channel><title>t</title><item><description> <![CDATA[<p>Hello</p> 1 > 0]]> </description></item></channel></rss>").unwrap();
    assert_eq!(f.items[0].description, "Hello\n1 > 0");
}

#[test]
fn entity_decoding_and_less_than_in_text() {
    // Audit case: `a &lt; b and c &gt; d` lost the middle.
    let f = parse("<rss><channel><title>t</title><item><title>a &lt; b and c &gt; d</title><description>a &lt; b and c &gt; d</description></item></channel></rss>").unwrap();
    assert_eq!(f.items[0].title, "a < b and c > d");
    assert_eq!(f.items[0].description, "a < b and c > d");
    let f = parse("<rss><channel><title>t</title><item><title>It&#8217;s&nbsp;fine &amp;amp</title></item></channel></rss>").unwrap();
    assert_eq!(f.items[0].title, "It\u{2019}s fine &amp");
}

#[test]
fn escaped_html_in_descriptions_becomes_text() {
    let f = parse("<rss><channel><title>t</title><item><description>&lt;p&gt;One&lt;br/&gt;two &lt;a href=&quot;x&quot;&gt;link&lt;/a&gt;&lt;/p&gt;&lt;p&gt;Three&amp;nbsp;3&lt;/p&gt;</description></item></channel></rss>").unwrap();
    assert_eq!(f.items[0].description, "One\ntwo link\n\nThree 3");
}

#[test]
fn atom_feeds() {
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Blog</title><subtitle>Notes</subtitle>
        <link href="https://b.test/" rel="alternate"/><link href="https://b.test/feed" rel="self"/>
        <entry><title>One</title><link href="https://b.test/1"/><link rel="enclosure" href="https://b.test/1.mp3"/>
        <updated>2026-02-13T10:00:00Z</updated><summary>Sum &amp; stuff</summary></entry>
        <entry><title type="html">Two &amp;amp; more</title><link rel="alternate" href="https://b.test/2?a=1&amp;b=2"></link>
        <published>2026-02-12</published><content type="html">&lt;p&gt;Body&lt;/p&gt;</content></entry></feed>"#;
    let f = parse(atom).unwrap();
    assert_eq!(f.format, Format::Atom);
    assert_eq!(f.title, "Blog");
    assert_eq!(f.description, "Notes");
    assert_eq!(f.link, "https://b.test/");
    assert_eq!(f.items.len(), 2);
    assert_eq!(f.items[0].link, "https://b.test/1");
    assert_eq!(f.items[0].date, "2026-02-13T10:00:00Z");
    assert_eq!(f.items[0].description, "Sum & stuff");
    assert_eq!(f.items[1].title, "Two &amp; more");
    assert_eq!(f.items[1].link, "https://b.test/2?a=1&b=2");
    assert_eq!(f.items[1].description, "Body");
}

#[test]
fn rss1_rdf_items_outside_channel() {
    let rdf = r#"<rdf:RDF><channel><title>R</title></channel><item><title>I</title><link>http://x/</link><dc:date>2026-01-01</dc:date></item></rdf:RDF>"#;
    let f = parse(rdf).unwrap();
    assert_eq!(f.title, "R");
    assert_eq!(f.items[0].title, "I");
    assert_eq!(f.items[0].date, "2026-01-01");
}

#[test]
fn errors() {
    assert_eq!(parse(""), Err(ParseError::Empty));
    assert_eq!(parse("  \n\t"), Err(ParseError::Empty));
    assert_eq!(parse("hello world"), Err(ParseError::NotAFeed));
    assert_eq!(parse("<html><body>no feed</body></html>"), Err(ParseError::NotAFeed));
    assert_eq!(parse("<a><b><c>"), Err(ParseError::NotAFeed));
    let deep = "<rss>".to_string() + &"<x>".repeat(500);
    assert_eq!(parse(&deep), Err(ParseError::TooDeep));
    // An empty feed is a feed, with no items.
    let f = parse("<rss><channel><title>Empty</title></channel></rss>").unwrap();
    assert!(f.items.is_empty());
}

#[test]
fn item_cap_and_field_caps() {
    let mut s = String::from("<rss><channel><title>t</title>");
    for i in 0..(MAX_ITEMS + 25) {
        s.push_str(&format!("<item><title>i{i}</title></item>"));
    }
    s.push_str("</channel></rss>");
    let f = parse(&s).unwrap();
    assert_eq!(f.items.len(), MAX_ITEMS);
    assert!(f.items_capped);
    let big = "word ".repeat(10_000);
    let f = parse(&format!("<rss><channel><title>t</title><item><title>{big}</title><description>{big}</description><link>{big}</link></item></channel></rss>")).unwrap();
    assert!(f.items[0].title.chars().count() <= 200);
    assert!(f.items[0].description.chars().count() <= 4000);
    assert!(f.items[0].link.chars().count() <= 500);
}

#[test]
fn less_than_that_is_not_a_tag_survives_html_to_text() {
    assert_eq!(html_to_text("1 < 2 and 3 > 2", 100), "1 < 2 and 3 > 2");
    assert_eq!(html_to_text("a <b>bold</b> <br> c", 100), "a bold\nc");
    assert_eq!(html_to_text("<p>x</p><p></p><p></p><p>y</p>", 100), "x\n\ny");
    assert_eq!(html_to_text("trailing <", 100), "trailing <");
    assert_eq!(html_to_text("<unclosed tag text", 100), "<unclosed tag text");
    assert_eq!(html_to_text("&lt;not a tag&gt;", 100), "<not a tag>");
    assert_eq!(html_to_text("", 100), "");
    assert_eq!(html_to_text("abcdef", 4), "abc\u{2026}");
}

#[test]
fn truncating_a_valid_feed_anywhere_never_panics() {
    let doc = format!("{RSS}\n<!-- end -->");
    let chars: Vec<char> = doc.chars().collect();
    for i in 0..=chars.len() {
        let s: String = chars[..i].iter().collect();
        let _ = parse(&s);
        // Also drop one character from the middle and corrupt one.
        if i < chars.len() {
            let mut c = chars.clone();
            c.remove(i);
            let _ = parse(&c.iter().collect::<String>());
            let mut c = chars.clone();
            c[i] = '<';
            let _ = parse(&c.iter().collect::<String>());
            let mut c = chars.clone();
            c[i] = '&';
            let _ = parse(&c.iter().collect::<String>());
        }
    }
}

#[test]
fn garbage_inputs() {
    for s in [
        "<", ">", "<<<<", "<item>", "</item>", "<item></item>", "<rss><item>", "<rss></rss></rss>", "<![CDATA[", "&&&&", "<?xml",
        "<rss><channel><item><title>", "\u{0}", "<rss><channel><title>\u{e9}\u{4e2d}\u{1f600}</title>", "<feed><entry><link href=",
        "<feed><entry><link href=\"x\"", "<rss><item><title>a</title></item></item></item>", "<item><item><item>",
    ] {
        let _ = parse(s);
    }
    let alphabet: Vec<char> = "<>/!?[]&;\"'= itemlnkrsschandvF\u{e9}\n".chars().collect();
    let mut x: u64 = 0x1234_5678_9ABC_DEF1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..4000 {
        let len = (next() % 60) as usize;
        let mut s = String::from(if next() % 2 == 0 { "<rss><channel>" } else { "" });
        s.extend((0..len).map(|_| alphabet[(next() as usize) % alphabet.len()]));
        let _ = parse(&s);
    }
}

#[test]
fn large_inputs_are_fast() {
    let item = "<item><title>T &amp; U</title><description>&lt;p&gt;a&amp;nbsp;b&lt;/p&gt;</description></item>";
    let s = format!("<rss><channel><title>t</title>{}</channel></rss>", item.repeat(20_000));
    let t = std::time::Instant::now();
    let f = parse(&s).unwrap();
    assert_eq!(f.items.len(), MAX_ITEMS);
    assert!(t.elapsed().as_millis() < 3000);
}
