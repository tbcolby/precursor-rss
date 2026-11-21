//! Screen state machine for RSS Viewer. The shell maps device keys to [`Key`],
//! calls [`Model::on_key`], and draws from the accessors.
//!
//! Screens: `Samples` (pick a built-in feed, the last typed feed, or type one),
//! `Input` (type feed XML), `Feed` (item list) and `Article` (one item, paged).
//! There is no network: feeds come from the samples or from typed text.

use precursor_appkit_core::keys::Key;
use precursor_appkit_core::layout::ListState;
use precursor_appkit_core::text::{wrap, Pager, TextField};
use serde::{Deserialize, Serialize};

use crate::feed::{self, Feed, Format};

pub const STATE_VERSION: u32 = 1;
/// Longest feed text the input field accepts, in characters.
pub const MAX_INPUT_CHARS: usize = 8000;

/// Built-in feeds. Every headline is invented; the app says so wherever they show.
pub const SAMPLES: &[(&str, &str)] = &[
    (
        "Tech (RSS)",
        r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Sample Tech Daily</title><description>Invented headlines for trying the viewer</description><item><title>Handhelds gain new apps</title><description>A made-up story about a community app store passing thirty titles.</description><pubDate>Thu, 13 Feb 2026</pubDate></item><item><title>Chip makers &amp; open designs</title><description><![CDATA[<p>Another invented item. It has <b>markup</b> in a CDATA section.</p><p>A second paragraph, with &amp; and 1 < 2.</p>]]></description><pubDate>Wed, 12 Feb 2026</pubDate></item><item><title>Language milestone</title><description>Entities like &#8217; and &mdash; are decoded.</description><pubDate>Tue, 11 Feb 2026</pubDate></item></channel></rss>"#,
    ),
    (
        "Science (RSS)",
        r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Sample Science Brief</title><image><title>Logo (not the feed title)</title></image><item><title>Invented element found</title><description>Nothing here is real.</description><pubDate>Thu, 13 Feb 2026</pubDate></item><item><title>Imaginary probe lands</title><description>Also invented.</description><pubDate>Wed, 12 Feb 2026</pubDate></item></channel></rss>"#,
    ),
    (
        "Blog (Atom)",
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Sample Blog</title><subtitle>An invented Atom feed</subtitle><link href="https://blog.example/" rel="alternate"/><entry><title>First post</title><link href="https://blog.example/1"/><updated>2026-02-13T10:00:00Z</updated><summary>Atom entries use summary and link href.</summary></entry><entry><title>Second post</title><link href="https://blog.example/2"/><updated>2026-02-12T09:30:00Z</updated><content type="html">&lt;p&gt;Escaped HTML becomes text.&lt;/p&gt;</content></entry></feed>"#,
    ),
    (
        "Cut-off feed",
        r#"<rss><channel><title>Sample Truncated Feed</title><item><title>Complete item</title><description>This one is whole.</description></item><item><title>Item cut off mid-way</title><description>The feed ends in the middle of this"#,
    ),
];

/// Where the feed on screen came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Sample,
    Typed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub version: u32,
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Written by a newer version of the app; don't overwrite it.
    NewerVersion(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Samples,
    Input,
    Feed,
    Article,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    Stay,
    Leave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub list_rows: usize,
    pub text_rows: usize,
    pub text_cols: usize,
}

impl Default for Viewport {
    fn default() -> Self { Viewport { list_rows: 10, text_rows: 14, text_cols: 36 } }
}

pub struct Model {
    mode: Mode,
    samples: ListState,
    input: TextField,
    error: Option<String>,
    feed: Option<Feed>,
    source: Source,
    items: ListState,
    article_idx: usize,
    article: Vec<String>,
    pager: Pager,
    viewport: Viewport,
    dirty: bool,
}

impl Default for Model {
    fn default() -> Self { Self::new() }
}

impl Model {
    pub fn new() -> Self {
        Model {
            mode: Mode::Samples,
            samples: ListState::default(),
            input: TextField::with_max(MAX_INPUT_CHARS),
            error: None,
            feed: None,
            source: Source::Sample,
            items: ListState::default(),
            article_idx: 0,
            article: Vec::new(),
            pager: Pager::new(0, 1),
            viewport: Viewport::default(),
            dirty: false,
        }
    }

    pub fn mode(&self) -> Mode { self.mode }

    pub fn input_text(&self) -> &str { self.input.as_str() }

    pub fn feed(&self) -> Option<&Feed> { self.feed.as_ref() }

    // ----- persistence ---------------------------------------------------

    pub fn dirty(&self) -> bool { self.dirty }

    pub fn mark_saved(&mut self) { self.dirty = false; }

    pub fn saved(&self) -> Saved { Saved { version: STATE_VERSION, input: self.input.as_str().to_string() } }

    pub fn restore(&mut self, s: Saved) -> Result<(), LoadError> {
        if s.version > STATE_VERSION {
            return Err(LoadError::NewerVersion(s.version));
        }
        self.input.set(&s.input);
        self.dirty = false;
        Ok(())
    }

    // ----- viewport ------------------------------------------------------

    pub fn set_viewport(&mut self, v: Viewport) {
        let v = Viewport { list_rows: v.list_rows.max(1), text_rows: v.text_rows.max(1), text_cols: v.text_cols.max(8) };
        if v == self.viewport {
            return;
        }
        self.viewport = v;
        if self.mode == Mode::Article {
            self.build_article();
            self.pager.resize(self.article.len(), v.text_rows);
        }
        self.items.clamp(self.item_count(), v.list_rows);
        self.samples.clamp(self.sample_rows().len(), v.list_rows);
    }

    fn item_count(&self) -> usize { self.feed.as_ref().map_or(0, |f| f.items.len()) }

    // ----- keys ----------------------------------------------------------

    pub fn on_key(&mut self, key: Key) -> Out {
        match self.mode {
            Mode::Samples => self.key_samples(key),
            Mode::Input => self.key_input(key),
            Mode::Feed => self.key_feed(key),
            Mode::Article => self.key_article(key),
        }
    }

    /// Rows on the first screen: samples, the last typed feed (if any), "type one".
    fn sample_rows(&self) -> Vec<String> {
        let mut rows: Vec<String> = SAMPLES.iter().map(|(n, _)| format!("{n} (sample)")).collect();
        if !self.input.is_empty() {
            rows.push("Last typed feed".into());
        }
        rows.push("Type or paste feed XML".into());
        rows
    }

    fn key_samples(&mut self, key: Key) -> Out {
        let n = self.sample_rows().len();
        let rows = self.viewport.list_rows;
        match key {
            Key::Up => self.samples.step(-1, n, rows),
            Key::Down => self.samples.step(1, n, rows),
            Key::Enter | Key::Right => {
                let i = self.samples.selected;
                if i < SAMPLES.len() {
                    self.load(SAMPLES[i].1, Source::Sample);
                } else if i == n - 1 {
                    self.error = None;
                    self.mode = Mode::Input;
                } else {
                    let text = self.input.as_str().to_string();
                    self.load(&text, Source::Typed);
                }
            }
            Key::F(1) => {
                self.error = None;
                self.mode = Mode::Input;
            }
            k if k.is_back() => return Out::Leave,
            _ => {}
        }
        Out::Stay
    }

    fn load(&mut self, xml: &str, source: Source) {
        match feed::parse(xml) {
            Ok(f) => {
                self.feed = Some(f);
                self.source = source;
                self.items = ListState::default();
                self.error = None;
                self.mode = Mode::Feed;
            }
            Err(e) => {
                self.error = Some(e.to_string());
                self.mode = Mode::Input;
            }
        }
    }

    fn key_input(&mut self, key: Key) -> Out {
        match key {
            Key::Char(c) => {
                if self.input.insert(c) {
                    self.dirty = true;
                    self.error = None;
                }
            }
            Key::Left => self.input.left(),
            Key::Right => self.input.right(),
            Key::Up => self.input.home(),
            Key::Down => self.input.end(),
            Key::Backspace => {
                if self.input.is_empty() {
                    self.mode = Mode::Samples;
                } else if self.input.backspace() {
                    self.dirty = true;
                    self.error = None;
                }
            }
            Key::Enter => {
                let text = self.input.as_str().to_string();
                self.load(&text, Source::Typed);
            }
            Key::F(2) => {
                if !self.input.is_empty() {
                    self.input.clear();
                    self.dirty = true;
                    self.error = None;
                }
            }
            Key::F(4) => self.mode = Mode::Samples,
            _ => {}
        }
        Out::Stay
    }

    fn key_feed(&mut self, key: Key) -> Out {
        let n = self.item_count();
        let rows = self.viewport.list_rows;
        match key {
            Key::Up => self.items.step(-1, n, rows),
            Key::Down => self.items.step(1, n, rows),
            Key::Enter | Key::Right => {
                if n > 0 {
                    self.open_article(self.items.selected);
                }
            }
            Key::Left => self.mode = Mode::Samples,
            k if k.is_back() => self.mode = Mode::Samples,
            _ => {}
        }
        Out::Stay
    }

    fn open_article(&mut self, idx: usize) {
        self.article_idx = idx;
        self.build_article();
        self.pager = Pager::new(self.article.len(), self.viewport.text_rows);
        self.mode = Mode::Article;
    }

    fn build_article(&mut self) {
        let cols = self.viewport.text_cols;
        let Some(item) = self.feed.as_ref().and_then(|f| f.items.get(self.article_idx)) else {
            self.article.clear();
            return;
        };
        let mut lines = wrap(&item.title, cols);
        if !item.date.is_empty() {
            lines.extend(wrap(&item.date, cols));
        }
        if !item.link.is_empty() {
            lines.extend(wrap(&item.link, cols));
        }
        lines.push(String::new());
        if item.description.is_empty() {
            lines.push("(no description)".into());
        } else {
            lines.extend(wrap(&item.description, cols));
        }
        self.article = lines;
    }

    fn key_article(&mut self, key: Key) -> Out {
        let n = self.item_count();
        match key {
            Key::Up => {
                self.pager.prev_page();
            }
            Key::Down => {
                self.pager.next_page();
            }
            Key::Left if self.article_idx > 0 => {
                self.items.selected = self.article_idx - 1;
                self.items.clamp(n, self.viewport.list_rows);
                self.open_article(self.article_idx - 1);
            }
            Key::Right if self.article_idx + 1 < n => {
                self.items.selected = self.article_idx + 1;
                self.items.clamp(n, self.viewport.list_rows);
                self.open_article(self.article_idx + 1);
            }
            Key::Enter => self.mode = Mode::Feed,
            k if k.is_back() => self.mode = Mode::Feed,
            _ => {}
        }
        Out::Stay
    }

    // ----- what to draw --------------------------------------------------

    pub fn title(&self) -> String {
        match self.mode {
            Mode::Samples => "RSS Viewer".into(),
            Mode::Input => "Feed XML".into(),
            Mode::Feed | Mode::Article => self.feed.as_ref().map(|f| f.title.clone()).unwrap_or_default(),
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.mode {
            Mode::Samples => "↑↓ move · ⏎ open · F1 type · ⌫ exit",
            Mode::Input => "⏎ parse · F2 clear · F4 back",
            Mode::Feed => "↑↓ move · ⏎ read · ⌫ back",
            Mode::Article => "↑↓ page · ←→ item · ⌫ back",
        }
    }

    /// Rows for the Samples and Feed lists.
    pub fn list_items(&self) -> Vec<String> {
        match self.mode {
            Mode::Samples => self.sample_rows(),
            Mode::Feed => self.feed.as_ref().map(|f| f.items.iter().map(|i| i.title.clone()).collect()).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub fn list_state(&self) -> &ListState {
        if self.mode == Mode::Samples {
            &self.samples
        } else {
            &self.items
        }
    }

    /// Empty-state message when a list has nothing to show.
    pub fn empty_note(&self) -> Option<&'static str> {
        (self.mode == Mode::Feed && self.item_count() == 0).then_some("This feed has no items.")
    }

    /// One line under the lists: where the feed came from, position, date, warnings.
    pub fn status(&self) -> String {
        match self.mode {
            Mode::Samples => "No network: samples, or feed text you type".into(),
            Mode::Feed | Mode::Article => {
                let Some(f) = &self.feed else { return String::new() };
                let mut s = String::new();
                if self.source == Source::Sample {
                    s.push_str("Sample, invented. ");
                }
                if f.truncated_input {
                    s.push_str("Feed cut off. ");
                }
                if f.items_capped {
                    s.push_str(&format!("First {} items only. ", feed::MAX_ITEMS));
                }
                let idx = if self.mode == Mode::Feed { self.items.selected } else { self.article_idx };
                if !f.items.is_empty() {
                    s.push_str(&format!(
                        "{} {}/{}",
                        match f.format {
                            Format::Rss => "RSS",
                            Format::Atom => "Atom",
                        },
                        idx + 1,
                        f.items.len()
                    ));
                    if self.mode == Mode::Feed {
                        if let Some(it) = f.items.get(idx) {
                            if !it.date.is_empty() {
                                s.push_str(&format!(" · {}", it.date));
                            }
                        }
                    }
                }
                s
            }
            Mode::Input => String::new(),
        }
    }

    pub fn error(&self) -> Option<&str> { self.error.as_deref() }

    /// The input as hard-wrapped lines of `cols` chars with a `|` cursor,
    /// windowed to `rows` lines so the cursor is always visible.
    pub fn input_view(&self, cols: usize, rows: usize) -> Vec<String> {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let text = self.input.display_with_cursor('|');
        let chars: Vec<char> = text.chars().collect();
        let lines: Vec<String> = chars.chunks(cols).map(|c| c.iter().collect()).collect();
        let cursor_line = self.input.cursor() / cols;
        let first = (cursor_line + 1).saturating_sub(rows);
        lines.into_iter().skip(first).take(rows).collect()
    }

    /// Lines on the current article page.
    pub fn article_page(&self) -> &[String] { &self.article[self.pager.range()] }

    pub fn article_label(&self) -> String { self.pager.label() }
}

#[cfg(test)]
mod tests;
