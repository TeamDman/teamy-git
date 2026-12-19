//! Explicit, local-only decisions. No daemon, model installation or network fallback.
//! The review supplies a bounded text excerpt and fixed alternatives. Only their
//! numbers and relative scores can be returned to the reader.
#![forbid(unsafe_code)]

mod consensus;
pub use consensus::Consensus;
mod choice;
mod content;
mod decision;
mod output;
mod process;
mod request;
mod result;
mod score;

use choice::Choice;
use content::Content;
pub use decision::Decision;
use output::Output;
use request::Request;
use result::ResultSet;
use score::Score;
use std::ops::RangeInclusive;

pub const OPTIONS: RangeInclusive<usize> = 2..=20;
const MODEL: &str = "julia-1";
