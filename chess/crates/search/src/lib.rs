//! Evaluation and search. Knows nothing about UCI or any user interface.

mod clock;
pub mod eval;
pub mod level;
pub mod search;
pub mod time;
pub mod tt;

pub use search::{Info, Limits, MATE, MATE_BOUND, Searcher};
