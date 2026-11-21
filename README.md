# precursor-rss: RSS Viewer

A viewer for RSS and Atom feeds on the [Precursor](https://precursor.dev). **It does not fetch anything**: there is no network, DNS or TLS code in the app. You read feeds by typing their XML in, by loading the last feed you typed, or from four built-in sample feeds (every headline in them is invented, and the app says so on screen).

## Features

- **Formats:** RSS 2.0, RSS 1.0 items, and Atom (`<entry>`, `<link href>`, `<summary>`/`<content>`, `<updated>`).
- **Careful parser.** It reads the markup front to back instead of searching for substrings: the feed title comes from the channel itself (not an `<image>` logo or the first item), `<items>` isn't mistaken for `<item>`, a stray `</item>` or a missing one doesn't merge or drop items, CDATA is taken literally, and `a &lt; b` keeps its text. Feeds that are cut off keep what they have and say "Feed cut off". Garbage and truncated input produce an error message or a shorter feed, never a crash.
- **Readable text.** Descriptions are treated as HTML: tags are removed (`<br>` and `<p>` become line breaks), and character references (`&#8217;`, `&nbsp;`, `&mdash;` ...) are decoded.
- **Item list that scrolls**, position and date in a status line, and **paged articles** showing title, date, link and description, with Left/Right to move to the previous/next item.
- Feed text you type is kept between runs ("Last typed feed").

## Keys

| Screen | Key | Action |
|---|---|---|
| Start | ↑ ↓, Enter | Choose and open a sample, the last typed feed, or "Type or paste feed XML" |
| | F1 | Go straight to typing |
| | Backspace / F4 | Leave the app |
| Type | type | Insert at the cursor (up to 8000 characters) |
| | ← → | Move the cursor |
| | ↑ ↓ | Jump to start / end |
| | Enter | Parse; an error is shown below the text |
| | Backspace | Delete a character; on empty text, back |
| | F2 / F4 | Clear / back to the start screen |
| Feed | ↑ ↓ | Move |
| | Enter or → | Read the item |
| | Backspace / F4 / ← | Back to the start screen |
| Article | ↑ ↓ | Previous / next page |
| | ← → | Previous / next item |
| | Enter, Backspace, F4 | Back to the feed |

The menu key `∴` opens the system menu; the app never sees it.

## Storage

PDDB dictionary `rss-viewer`, key `input`: `{"version":1,"input":"<text>"}`, the last text you typed. Written only when it changed, when the app goes to the background or you leave it. When a PDDB basis is locked or unlocked the saved text is reloaded and any open feed is dropped. Data that can't be read, or comes from a newer version, is left untouched and not overwritten. Sample feeds are built into the app and are not stored.

## Limitations

- **No fetching.** Getting a real feed onto the device means typing it. A real reader needs network and TLS support and a stored list of feed URLs; none of that exists here. (The parser is bounded and panic-free so it is ready for that, but it would need its own security design.)
- Typing is the only way in, 8000 characters at most. There is no paste, no file import and no export.
- Only the first 100 items of a feed are kept (the status line says so). Titles are cut at 200 characters, descriptions at 4000, links at 500.
- Not an XML validator: it accepts sloppy markup. Namespaces are not resolved; elements are matched by their written names (`pubDate`, `dc:date`, `content:encoded` ...). Images, enclosures and categories are ignored. Plain-text rendering loses formatting such as tables and lists beyond line breaks.
- No read/unread state, no favourites, no search.
- Lines are wrapped at a conservative character width, so text can look narrower than the screen.
- Renode capture not yet run. `capture.py` is written but not executed; verification so far is the hosted build, clippy, lint and the host tests in `core/`.

## Build and test

```bash
cd core && cargo test                                   # host tests
cd ../xous-dev-toolkit
bin/integrate --xous-root <xous-core> --grade -v ../precursor-rss
```

The app lives at `xous-core/apps/rss-viewer/`; add the `manifest-fragment.json` entry to `apps/manifest.json` (`bin/integrate` does this). The manifest key, package name and `gam::APP_NAME_RSS_VIEWER` must match. The package was renamed from `rss-reader` to `rss-viewer` because it isn't a reader of live feeds.

## Development

Developed with [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit).

## Author

Made by Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Contact: [tyler@colbysdatamovers.com](mailto:tyler@colbysdatamovers.com) | [GitHub Issues](https://github.com/tbcolby/precursor-rss/issues)

## License

Apache License, Version 2.0. See [LICENSE](LICENSE).
