# RSS Viewer: agent notes

Rebuilt 2026-11-21 on `precursor-appkit` (strategy R). Read `CLAUDE.md` for layout.
Invariants with tests in `core/`:

- No input can panic the parser (`</item><item>`, truncated tags, garbage,
  every truncation/corruption point of a real feed).
- Channel title never comes from `<image>` or from the first item; `<items>` is
  not an item; unclosed items don't merge.
- CDATA is literal; entities decode once and linearly; `a < b` survives.
- The README says there is no network fetch, because there isn't.
- Every screen exits on Backspace or F4.
