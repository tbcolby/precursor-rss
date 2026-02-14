# RSS Reader — Build Notes
## What This Is
RSS 2.0 feed parser and reader for Precursor.
## Key Decisions
- Custom XML tag extraction (not full XML parser), HTML stripping, entity decoding
- 3 sample feeds with embedded RSS XML for offline testing
- 4 states: Samples, Input, FeedView, ArticleView
