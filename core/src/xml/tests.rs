use super::*;

fn toks(s: &str) -> Vec<Token<'_>> { Tokenizer::new(s).collect() }

fn start<'a>(name: &'a str, attrs: &'a str) -> Token<'a> { Token::Start { name, attrs, self_closing: false } }

#[test]
fn basic_tokens() {
    assert_eq!(
        toks("<a x=\"1\">hi<b/></a>"),
        vec![start("a", "x=\"1\""), Token::Text("hi"), Token::Start { name: "b", attrs: "", self_closing: true }, Token::End { name: "a" }]
    );
}

#[test]
fn cdata_comments_pi_doctype() {
    assert_eq!(toks("<![CDATA[<p>1 > 0]]>"), vec![Token::CData("<p>1 > 0</p>".replace("</p>", "").as_str())]);
    assert_eq!(toks("<!-- c --><?xml version=\"1.0\"?><!DOCTYPE rss><a/>").len(), 1);
    assert_eq!(toks("<!DOCTYPE x [<!ENTITY a \"b\">]><a/>").len(), 1);
    assert_eq!(toks(" <![CDATA[ x ]]> "), vec![Token::Text(" "), Token::CData(" x "), Token::Text(" ")]);
}

#[test]
fn quoted_gt_does_not_end_a_tag() {
    assert_eq!(toks("<a href=\"x>y\">t"), vec![start("a", "href=\"x>y\""), Token::Text("t")]);
    assert_eq!(toks("<a t='1>2'/>"), vec![Token::Start { name: "a", attrs: "t='1>2'", self_closing: true }]);
}

#[test]
fn stray_lt_is_text() {
    assert_eq!(toks("a < b"), vec![Token::Text("a "), Token::Text("< b")]);
    assert_eq!(toks("1<2"), vec![Token::Text("1"), Token::Text("<2")]);
    assert_eq!(toks("<"), vec![Token::Text("<")]);
    assert_eq!(toks("< a>"), vec![Token::Text("< a>")]);
}

#[test]
fn truncated_markup_ends_the_stream() {
    assert_eq!(toks("<a>text<b"), vec![start("a", ""), Token::Text("text")]);
    assert_eq!(toks("<a>x</a"), vec![start("a", ""), Token::Text("x")]);
    assert_eq!(toks("<a>x<!-- never closed"), vec![start("a", ""), Token::Text("x")]);
    assert_eq!(toks("<a x=\"never closed>t"), vec![]);
    assert_eq!(toks("<![CDATA[cut"), vec![Token::CData("cut")]);
    assert_eq!(toks("<?xml"), vec![]);
    assert_eq!(toks("<!DOCTYPE"), vec![]);
    assert_eq!(toks("</>"), vec![]);
}

#[test]
fn attribute_lookup() {
    assert_eq!(attr("href=\"a&amp;b\" rel='alt'", "href").as_deref(), Some("a&b"));
    assert_eq!(attr("href=\"a\" rel='alt'", "rel").as_deref(), Some("alt"));
    assert_eq!(attr("a=1 b=2", "b").as_deref(), Some("2"));
    assert_eq!(attr("hidden href=\"x\"", "href").as_deref(), Some("x"));
    assert_eq!(attr("href=\"x\"", "rel"), None);
    assert_eq!(attr("", "x"), None);
    assert_eq!(attr("x=\"unterminated", "x").as_deref(), Some("unterminated"));
    assert_eq!(attr("x=", "x").as_deref(), Some(""));
    assert_eq!(attr("=", "x"), None);
    assert_eq!(attr("x = \"1\"", "x").as_deref(), Some("1"));
}

#[test]
fn entities() {
    assert_eq!(decode_entities("a &lt; b &amp;&amp; c &gt; d"), "a < b && c > d");
    assert_eq!(decode_entities("&quot;&apos;"), "\"'");
    assert_eq!(decode_entities("it&#8217;s &#x2014; ok&nbsp;now"), "it\u{2019}s \u{2014} ok now");
    assert_eq!(decode_entities("&hellip;&copy;&euro;"), "\u{2026}\u{a9}\u{20ac}");
    // Unknown or malformed: left alone.
    assert_eq!(decode_entities("AT&T & &bogus; &#; &#x; &#xZZ; &amp"), "AT&T & &bogus; &#; &#x; &#xZZ; &amp");
    assert_eq!(decode_entities("&#0;&#xD800;&#1114112;"), "\u{fffd}\u{fffd}\u{fffd}");
    assert_eq!(decode_entities("&#99999999999;"), "&#99999999999;");
    assert_eq!(decode_entities("&&amp;&"), "&&&");
    assert_eq!(decode_entities("\u{e9}&amp;\u{4e2d}"), "\u{e9}&\u{4e2d}");
    assert_eq!(decode_entities("&amp;lt;"), "&lt;"); // one level only
    // Borrowed when nothing to do.
    assert!(matches!(decode_entities("plain"), Cow::Borrowed(_)));
}

#[test]
fn many_ampersands_are_linear() {
    let s = "&".repeat(200_000);
    let t = std::time::Instant::now();
    assert_eq!(decode_entities(&s).len(), 200_000);
    assert!(t.elapsed().as_millis() < 2000, "decode_entities must not be quadratic");
    let s = "&amp;".repeat(100_000);
    assert_eq!(decode_entities(&s).len(), 100_000);
}

#[test]
fn never_panics_or_loops_on_garbage() {
    let alphabet: Vec<char> = "<>/!?-[]&;#x\"'= abCDATA\u{e9}\u{4e2d}\n".chars().collect();
    let mut x: u64 = 0xDEADBEEFCAFEF00D;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..5000 {
        let len = (next() % 40) as usize;
        let s: String = (0..len).map(|_| alphabet[(next() as usize) % alphabet.len()]).collect();
        let n = Tokenizer::new(&s).count();
        assert!(n <= s.len() + 1);
        let _ = decode_entities(&s);
        let _ = attr(&s, "a");
    }
}
