//! Thai Braille Studio engine.
//!
//! Braille codes are described by rule files (TOML, see [`rules`]); the engine compiles them and translates
//! text to braille cells, keeping the source of every cell. Thai is a first-class language: Thai syllable
//! structure is expressed directly in the rules.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod back;
pub mod batch;
pub mod builtin;
pub mod i18n;
pub mod capitals;
pub mod corrections;
pub mod backup;
pub mod goto;
pub mod langs;
pub mod zh;
pub mod simbraille;
pub mod pictures;
pub mod update;
pub mod document;
pub mod format;
pub mod import;
pub mod cells;
pub mod music;
pub mod nemeth;
pub mod normalize;
pub mod ocr;
pub mod paper;
pub mod pdf;
pub mod repair;
pub mod report;
pub mod rules;
pub mod settings;
pub mod structured;
pub mod tactile;
pub mod thai2;
pub mod translate;
pub mod xml;

pub use rules::{RuleError, RuleSet};
pub use translate::Translation;
