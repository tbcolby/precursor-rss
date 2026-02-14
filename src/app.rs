//! State machine for RSS Reader.

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;

use crate::rss::{self, Feed, Item};

const KEY_UP: char = '\u{F700}';
const KEY_DOWN: char = '\u{F701}';
const KEY_LEFT: char = '\u{F702}';
const KEY_RIGHT: char = '\u{F703}';
const KEY_ENTER: char = '\u{000D}';
const KEY_BACKSPACE: char = '\u{0008}';
const KEY_MENU: char = '\u{2234}';

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppState {
    Samples,
    Input,
    FeedView,
    ArticleView,
}

pub struct RssApp {
    pub state: AppState,
    pub needs_redraw: bool,

    pub sample_cursor: usize,
    pub input: String,

    pub feed: Option<Feed>,
    pub item_cursor: usize,
    pub scroll: usize,

    pub error: Option<String>,
}

impl RssApp {
    pub fn new() -> Self {
        Self {
            state: AppState::Samples,
            needs_redraw: true,
            sample_cursor: 0,
            input: String::new(),
            feed: None,
            item_cursor: 0,
            scroll: 0,
            error: None,
        }
    }

    fn parse_feed(&mut self, xml: &str) {
        match rss::parse(xml) {
            Ok(feed) => {
                self.feed = Some(feed);
                self.item_cursor = 0;
                self.scroll = 0;
                self.error = None;
                self.state = AppState::FeedView;
            }
            Err(e) => {
                self.error = Some(e);
            }
        }
    }

    pub fn handle_key(&mut self, key: char) -> bool {
        self.needs_redraw = true;
        match self.state {
            AppState::Samples => self.handle_samples(key),
            AppState::Input => self.handle_input(key),
            AppState::FeedView => self.handle_feed(key),
            AppState::ArticleView => self.handle_article(key),
        }
    }

    fn handle_samples(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => return false,
            KEY_UP => {
                if self.sample_cursor > 0 { self.sample_cursor -= 1; }
            }
            KEY_DOWN => {
                if self.sample_cursor < rss::SAMPLE_FEEDS.len() - 1 { self.sample_cursor += 1; }
            }
            KEY_ENTER => {
                let (_, xml) = rss::SAMPLE_FEEDS[self.sample_cursor];
                self.parse_feed(xml);
            }
            KEY_RIGHT => {
                self.state = AppState::Input;
            }
            _ => {}
        }
        true
    }

    fn handle_input(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => { self.state = AppState::Samples; }
            KEY_BACKSPACE => { self.input.pop(); }
            KEY_ENTER => {
                if !self.input.is_empty() {
                    let xml = self.input.clone();
                    self.parse_feed(&xml);
                }
            }
            c if c >= ' ' && c <= '~' => {
                if self.input.len() < 4000 { self.input.push(c); }
            }
            _ => {}
        }
        true
    }

    fn handle_feed(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::Samples; }
            KEY_UP => {
                if self.item_cursor > 0 { self.item_cursor -= 1; }
            }
            KEY_DOWN => {
                if let Some(ref feed) = self.feed {
                    if self.item_cursor < feed.items.len().saturating_sub(1) {
                        self.item_cursor += 1;
                    }
                }
            }
            KEY_ENTER | KEY_RIGHT => {
                self.state = AppState::ArticleView;
            }
            _ => {}
        }
        true
    }

    fn handle_article(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT | KEY_ENTER => { self.state = AppState::FeedView; }
            KEY_UP => { if self.scroll > 0 { self.scroll -= 1; } }
            KEY_DOWN => { self.scroll += 1; }
            _ => {}
        }
        true
    }

    pub fn current_item(&self) -> Option<&Item> {
        self.feed.as_ref().and_then(|f| f.items.get(self.item_cursor))
    }
}
