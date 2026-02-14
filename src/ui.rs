//! UI rendering for RSS Reader.

extern crate alloc;
use alloc::format;
use alloc::string::String;

use gam::{Gam, Point, Line, TextView, TextBounds, GlyphStyle};
use crate::app::{RssApp, AppState};
use crate::rss;

const SCREEN_W: i16 = 336;
const HEADER_H: i16 = 30;
const FOOTER_Y: i16 = 490;

fn draw_header(gam: &Gam, title: &str) {
    gam.draw_rectangle(Point::new(0, 0), Point::new(SCREEN_W, HEADER_H)).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 2), Point::new(SCREEN_W - 8, HEADER_H)));
    tv.style = GlyphStyle::Bold; tv.invert = true;
    tv.text = String::from(title);
    gam.post_textview(&mut tv).ok();
}

fn draw_footer(gam: &Gam, text: &str) {
    gam.draw_line(Line::new(Point::new(0, FOOTER_Y), Point::new(SCREEN_W, FOOTER_Y))).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, FOOTER_Y + 4), Point::new(SCREEN_W - 8, FOOTER_Y + 40)));
    tv.style = GlyphStyle::Small;
    tv.text = String::from(text);
    gam.post_textview(&mut tv).ok();
}

pub fn draw(gam: &Gam, app: &RssApp) {
    gam.clear().ok();
    match app.state {
        AppState::Samples => draw_samples(gam, app),
        AppState::Input => draw_input(gam, app),
        AppState::FeedView => draw_feed(gam, app),
        AppState::ArticleView => draw_article(gam, app),
    }
    gam.redraw().ok();
}

fn draw_samples(gam: &Gam, app: &RssApp) {
    draw_header(gam, "RSS Reader");

    let start_y: i16 = 50;
    let line_h: i16 = 42;

    for (i, (name, _)) in rss::SAMPLE_FEEDS.iter().enumerate() {
        let y = start_y + (i as i16) * line_h;
        let selected = i == app.sample_cursor;
        if selected {
            gam.draw_rectangle(Point::new(4, y - 2), Point::new(SCREEN_W - 4, y + line_h - 6)).ok();
        }
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, y + line_h)));
        tv.style = GlyphStyle::Regular;
        if selected { tv.invert = true; }
        tv.text = format!("Sample: {}", name);
        gam.post_textview(&mut tv).ok();
    }

    if let Some(ref err) = app.error {
        let ey = start_y + (rss::SAMPLE_FEEDS.len() as i16) * line_h + 20;
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, ey), Point::new(SCREEN_W - 12, ey + 40)));
        tv.style = GlyphStyle::Small;
        tv.text = format!("Error: {}", err);
        gam.post_textview(&mut tv).ok();
    }

    draw_footer(gam, "Enter: load  Right: paste XML  Menu: quit");
}

fn draw_input(gam: &Gam, app: &RssApp) {
    draw_header(gam, "Paste RSS XML");
    gam.draw_line(Line::new(Point::new(4, 65), Point::new(SCREEN_W - 4, 65))).ok();
    let display = if app.input.is_empty() { String::from("_") } else { let mut s = app.input.clone(); s.push('_'); s };
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 68), Point::new(SCREEN_W - 8, 400)));
    tv.style = GlyphStyle::Small;
    tv.text = display;
    gam.post_textview(&mut tv).ok();
    draw_footer(gam, "Enter: parse  Menu: back");
}

fn draw_feed(gam: &Gam, app: &RssApp) {
    if let Some(ref feed) = app.feed {
        draw_header(gam, &feed.title);
        let start_y: i16 = 38;
        let line_h: i16 = 48;
        let visible = 9;

        for (i, item) in feed.items.iter().enumerate().take(visible) {
            let y = start_y + (i as i16) * line_h;
            let selected = i == app.item_cursor;
            if selected {
                gam.draw_rectangle(Point::new(4, y - 2), Point::new(SCREEN_W - 4, y + line_h - 4)).ok();
            }
            let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, y + 22)));
            tv.style = GlyphStyle::Regular;
            if selected { tv.invert = true; }
            tv.text = item.title.clone();
            gam.post_textview(&mut tv).ok();

            if !item.pub_date.is_empty() {
                let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(16, y + 22), Point::new(SCREEN_W - 12, y + line_h)));
                tv.style = GlyphStyle::Small;
                if selected { tv.invert = true; }
                tv.text = item.pub_date.clone();
                gam.post_textview(&mut tv).ok();
            }
        }
        draw_footer(gam, "Up/Down: browse  Enter: read  Left: back");
    }
}

fn draw_article(gam: &Gam, app: &RssApp) {
    if let Some(item) = app.current_item() {
        draw_header(gam, &item.title);
        if !item.pub_date.is_empty() {
            let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 36), Point::new(SCREEN_W - 8, 54)));
            tv.style = GlyphStyle::Small;
            tv.text = item.pub_date.clone();
            gam.post_textview(&mut tv).ok();
            gam.draw_line(Line::new(Point::new(8, 56), Point::new(SCREEN_W - 8, 56))).ok();
        }
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 60), Point::new(SCREEN_W - 8, FOOTER_Y - 10)));
        tv.style = GlyphStyle::Regular;
        tv.text = item.description.clone();
        gam.post_textview(&mut tv).ok();
        draw_footer(gam, "Left/Enter: back to feed");
    }
}
