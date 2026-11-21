# RSS Viewer: build notes

## What it is (and isn't)
A viewer for RSS 2.0, RSS 1.0 and Atom feeds that you type in, plus a few
invented sample feeds. **There is no network code**: no fetching, no TLS, no
feed URL list. If fetching is added, the parser is already bounded and
panic-free, but add `net` + TLS design (certificate checks, size/time limits)
first and update the README.

## Architecture
- `core/` (`rss-viewer-core`, no Xous deps, host-tested):
  - `xml`: forward-only tokenizer (tags with quoted attrs, text, CDATA,
    comments, PI, DOCTYPE), `attr`, linear `decode_entities`. Indices only ever
    come from `find`/`strip_prefix` on ASCII delimiters.
  - `feed`: RSS/Atom extraction: channel fields from elements directly under
    `channel`/`feed`, item fields directly under `item`/`entry`, items can't
    nest, unterminated items are kept and flagged, descriptions are HTML->text.
    Caps: 100 items, field lengths, nesting 128.
  - `model`: screen state machine (Samples, Input, Feed, Article).
- `src/main.rs` routes GAM messages (template pattern, no pump).
  `src/app.rs` saves the last typed feed (only if dirty), reloads on basis
  change, draws with `appkit::screen::Screen`.
- PDDB dict `rss-viewer`, key `input`: `{"version":1,"input":"..."}`.

## Rules worth remembering
- Never slice input by computed byte offsets; use the tokenizer.
- Sample feeds must stay obviously fictional and labelled (`Sample` titles, the
  "Sample, invented" status line); a test enforces the title prefix.
- Parser changes need a case in `core/src/feed/tests.rs` or `xml/tests.rs`; the
  truncation/mutation sweeps there must keep passing.

## Test / gate
```bash
cd core && cargo test
cd ../xous-dev-toolkit && bin/integrate --xous-root <xous-core> --grade -v ../precursor-rss
```
