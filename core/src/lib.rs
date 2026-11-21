//! Pure logic for RSS Viewer. Everything that can be tested without a device
//! lives here; the app crate only draws, persists and routes messages.
//!
//! There is no network code anywhere in this app: feeds are typed in or come
//! from the built-in (fictional) samples and the last typed feed.
//!
//! * [`xml`]: forward-only tokenizer. It never indexes outside the input and
//!   treats truncated or garbled markup as text or end of input.
//! * [`feed`]: RSS 2.0 / RSS 1.0 / Atom extraction on top of the tokenizer.
//! * [`model`]: the screen state machine, driven by `Key`s.

pub mod feed;
pub mod model;
pub mod xml;

pub use feed::{parse, Feed, Format, Item, ParseError, MAX_ITEMS};
pub use model::{LoadError, Mode, Model, Out, Saved, Source, Viewport, MAX_INPUT_CHARS, SAMPLES, STATE_VERSION};
