use super::*;

fn type_str(m: &mut Model, s: &str) {
    for c in s.chars() {
        m.on_key(Key::Char(c));
    }
}

fn open_sample(m: &mut Model, i: usize) {
    m.samples.selected = i;
    m.on_key(Key::Enter);
}

#[test]
fn every_sample_parses_and_is_labelled_fictional() {
    for (name, xml) in SAMPLES {
        let f = feed::parse(xml).unwrap_or_else(|e| panic!("sample {name}: {e}"));
        assert!(!f.items.is_empty(), "{name}");
        assert!(f.title.starts_with("Sample"), "{name} title {:?}", f.title);
    }
    for i in 0..SAMPLES.len() {
        let mut m = Model::new();
        open_sample(&mut m, i);
        assert_eq!(m.mode(), Mode::Feed, "sample {i}");
        assert!(m.status().contains("Sample, invented"), "{}", m.status());
        m.on_key(Key::Enter);
        assert_eq!(m.mode(), Mode::Article);
        assert!(m.status().contains("Sample, invented"));
    }
}

#[test]
fn samples_exercise_what_they_claim() {
    let science = feed::parse(SAMPLES[1].1).unwrap();
    assert_eq!(science.title, "Sample Science Brief"); // not the <image> title
    let cut = feed::parse(SAMPLES[3].1).unwrap();
    assert!(cut.truncated_input);
    assert_eq!(cut.items.len(), 2);
    let mut m = Model::new();
    open_sample(&mut m, 3);
    assert!(m.status().contains("Feed cut off"));
    let tech = feed::parse(SAMPLES[0].1).unwrap();
    assert_eq!(tech.items[1].title, "Chip makers & open designs");
    assert!(tech.items[1].description.contains("1 < 2"));
}

#[test]
fn browse_feed_and_read_articles() {
    let mut m = Model::new();
    open_sample(&mut m, 0);
    assert_eq!(m.title(), "Sample Tech Daily");
    assert_eq!(m.list_items().len(), 3);
    m.on_key(Key::Down);
    assert!(m.status().contains("RSS 2/3"));
    assert!(m.status().contains("Wed, 12 Feb 2026"));
    m.on_key(Key::Enter);
    assert_eq!(m.mode(), Mode::Article);
    assert_eq!(m.article_page()[0], "Chip makers & open designs");
    // Next / previous item without going back.
    m.on_key(Key::Right);
    assert_eq!(m.article_page()[0], "Language milestone");
    m.on_key(Key::Right); // at the last item: no change
    assert_eq!(m.article_page()[0], "Language milestone");
    m.on_key(Key::Left);
    m.on_key(Key::Left);
    m.on_key(Key::Left); // at the first item
    assert_eq!(m.article_page()[0], "Handhelds gain new apps");
    m.on_key(Key::Backspace);
    assert_eq!(m.mode(), Mode::Feed);
    // The list selection follows the article we left on.
    assert_eq!(m.list_state().selected, 0);
}

#[test]
fn long_article_is_paged_and_link_is_shown() {
    let long = "word ".repeat(400);
    let xml = format!("<rss><channel><title>t</title><item><title>T</title><link>https://x.test/a</link><description>{long}</description></item></channel></rss>");
    let mut m = Model::new();
    m.set_viewport(Viewport { list_rows: 8, text_rows: 10, text_cols: 30 });
    m.on_key(Key::F(1));
    type_str(&mut m, &xml);
    m.on_key(Key::Enter);
    assert_eq!(m.mode(), Mode::Feed);
    m.on_key(Key::Enter);
    let page = m.article_page().to_vec();
    assert_eq!(page[0], "T");
    assert_eq!(page[1], "https://x.test/a");
    assert!(m.article_label().starts_with("Page 1/"));
    let before = m.article_page().to_vec();
    m.on_key(Key::Down);
    assert_ne!(before, m.article_page());
    for _ in 0..100 {
        m.on_key(Key::Down);
    }
    let label = m.article_label();
    let (a, b) = label.trim_start_matches("Page ").split_once('/').unwrap();
    assert_eq!(a, b, "ends on the last page: {label}");
    m.on_key(Key::Up);
    assert_ne!(m.article_label(), label);
    // Resizing re-wraps without losing the place entirely.
    m.set_viewport(Viewport { list_rows: 8, text_rows: 10, text_cols: 60 });
    assert!(!m.article_page().is_empty());
}

#[test]
fn feed_list_scrolls_past_nine_items() {
    // Old list drew only nine rows with no offset.
    let mut xml = String::from("<rss><channel><title>t</title>");
    for i in 0..30 {
        xml.push_str(&format!("<item><title>Item {i}</title></item>"));
    }
    xml.push_str("</channel></rss>");
    let mut m = Model::new();
    m.set_viewport(Viewport { list_rows: 8, text_rows: 10, text_cols: 30 });
    m.on_key(Key::F(1));
    type_str(&mut m, &xml);
    m.on_key(Key::Enter);
    for _ in 0..20 {
        m.on_key(Key::Down);
    }
    let st = *m.list_state();
    assert_eq!(st.selected, 20);
    assert!(st.top <= 20 && 20 < st.top + 8, "{st:?}");
    assert!(m.status().contains("RSS 21/30"));
}

#[test]
fn bad_input_shows_an_error_and_stays_on_the_input_screen() {
    // Old app drew parse errors only on the Samples screen.
    let mut m = Model::new();
    m.on_key(Key::F(1));
    assert_eq!(m.mode(), Mode::Input);
    m.on_key(Key::Enter);
    assert_eq!(m.error(), Some("Nothing to parse"));
    type_str(&mut m, "hello");
    assert_eq!(m.error(), None, "editing clears the error");
    m.on_key(Key::Enter);
    assert_eq!(m.mode(), Mode::Input);
    assert!(m.error().unwrap().contains("Not an RSS or Atom feed"));
    m.on_key(Key::Char('x'));
    assert_eq!(m.error(), None);
}

#[test]
fn empty_feed_has_an_empty_state() {
    let mut m = Model::new();
    m.on_key(Key::F(1));
    type_str(&mut m, "<rss><channel><title>Empty</title></channel></rss>");
    m.on_key(Key::Enter);
    assert_eq!(m.mode(), Mode::Feed);
    assert_eq!(m.empty_note(), Some("This feed has no items."));
    m.on_key(Key::Enter); // nothing to open
    assert_eq!(m.mode(), Mode::Feed);
    m.on_key(Key::Backspace);
    assert_eq!(m.mode(), Mode::Samples);
}

#[test]
fn input_editing_and_limits() {
    let mut m = Model::new();
    m.on_key(Key::F(1));
    type_str(&mut m, &"x".repeat(MAX_INPUT_CHARS + 100));
    assert_eq!(m.input_text().chars().count(), MAX_INPUT_CHARS);
    m.on_key(Key::F(2));
    assert_eq!(m.input_text(), "");
    type_str(&mut m, "<a>\u{e9}\u{4e2d}");
    m.on_key(Key::Left);
    m.on_key(Key::Backspace);
    assert_eq!(m.input_text(), "<a>\u{4e2d}");
    // Backspace on empty goes back; F4 goes back with text.
    m.on_key(Key::F(4));
    assert_eq!(m.mode(), Mode::Samples);
    m.on_key(Key::F(1));
    m.on_key(Key::F(2));
    m.on_key(Key::Backspace);
    assert_eq!(m.mode(), Mode::Samples);
}

#[test]
fn last_typed_feed_appears_and_reloads() {
    let mut m = Model::new();
    assert_eq!(m.list_items().last().unwrap(), "Type or paste feed XML");
    assert!(!m.list_items().contains(&"Last typed feed".to_string()));
    m.restore(Saved { version: 1, input: "<rss><channel><title>Mine</title><item><title>X</title></item></channel></rss>".into() }).unwrap();
    let rows = m.list_items();
    assert_eq!(rows[rows.len() - 2], "Last typed feed");
    m.samples.selected = rows.len() - 2;
    m.on_key(Key::Enter);
    assert_eq!(m.title(), "Mine");
    assert!(!m.status().contains("Sample"), "typed feeds are not labelled as samples: {}", m.status());
}

#[test]
fn every_screen_exits_with_backspace_or_f4() {
    for back in [Key::Backspace, Key::F(4)] {
        let mut m = Model::new();
        open_sample(&mut m, 0);
        m.on_key(Key::Enter);
        assert_eq!(m.mode(), Mode::Article);
        assert_eq!(m.on_key(back), Out::Stay);
        assert_eq!(m.mode(), Mode::Feed);
        assert_eq!(m.on_key(back), Out::Stay);
        assert_eq!(m.mode(), Mode::Samples);
        assert_eq!(m.on_key(back), Out::Leave);
    }
    let mut m = Model::new();
    m.on_key(Key::F(1));
    type_str(&mut m, "abc");
    assert_eq!(m.on_key(Key::F(4)), Out::Stay);
    assert_eq!(m.mode(), Mode::Samples);
}

#[test]
fn dirty_and_saved_round_trip() {
    let mut m = Model::new();
    open_sample(&mut m, 0);
    assert!(!m.dirty(), "browsing samples changes nothing");
    m.on_key(Key::Backspace);
    m.on_key(Key::F(1));
    type_str(&mut m, "<rss/>");
    assert!(m.dirty());
    let s = m.saved();
    assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"version":1,"input":"<rss/>"}"#);
    let mut m2 = Model::new();
    m2.restore(s).unwrap();
    assert_eq!(m2.input_text(), "<rss/>");
    assert!(!m2.dirty());
    assert_eq!(m2.restore(Saved { version: 2, input: String::new() }), Err(LoadError::NewerVersion(2)));
    assert_eq!(m2.input_text(), "<rss/>");
}

#[test]
fn hostile_typed_feeds_do_not_crash_the_ui() {
    for xml in ["</item><item>", "<rss><item>", "<<<<", "&&&&&", "<![CDATA[", "<feed><entry><link href=", &"<x>".repeat(1000)] {
        let mut m = Model::new();
        m.on_key(Key::F(1));
        type_str(&mut m, xml);
        m.on_key(Key::Enter);
        if m.mode() == Mode::Feed {
            m.on_key(Key::Enter);
            m.on_key(Key::Down);
            m.on_key(Key::Right);
        }
        let _ = (m.title(), m.status(), m.list_items());
    }
}
