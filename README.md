# RSS Reader

An RSS 2.0 feed parser and reader for the [Precursor](https://precursor.dev) handheld, with sample feeds and article viewing on the 336×536 monochrome 1-bit display.

## Features

- **Custom RSS parser** — Extracts title, description, link, pubDate from RSS 2.0 XML
- **HTML stripping** — Removes HTML tags from descriptions
- **Entity decoding** — Handles &amp; &lt; &gt; &quot; &apos;
- **3 sample feeds** — Tech, Science, Security news
- **Article reader** — Full description view with date header

## Architecture

- `rss.rs` — RSS 2.0 XML parser, HTML stripping, entity decoding, sample feeds
- `app.rs` — 4-state machine (Samples → Input → FeedView → ArticleView)
- `ui.rs` — Feed list with dates, article view, XML input
- `main.rs` — Standard Xous event loop

---

## Development

This app was developed using the methodology described in [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit) — an LLM-assisted approach to Precursor app development on macOS ARM64.

---

## Author

Made by Tyler Colby — [Colby's Data Movers, LLC](https://colbysdatamovers.com)

Contact: [tyler@colbysdatamovers.com](mailto:tyler@colbysdatamovers.com) | [GitHub Issues](https://github.com/tbcolby/precursor-rss/issues)

---

## License

Licensed under the Apache License, Version 2.0.

See [LICENSE](LICENSE) for the full text.
