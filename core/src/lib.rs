//! dcmproof checks what a DICOM conversion did to the pixels.
//!
//! It decodes an original file and its converted version (another transfer syntax, another compression, another
//! archive), compares their samples value by value, and returns a [`Report`] whose [`Verdict`] says whether the
//! pixels are identical, whether a loss is declared by the converted file, or whether a loss went undeclared.
//!
//! ```no_run
//! let report = dcmproof::compare_files("original.dcm", "converted.dcm")?;
//! match report.verdict {
//!     dcmproof::Verdict::Identical { .. } => println!("lossless"),
//!     _ => println!("{:?}", report.verdict),
//! }
//! # Ok::<(), dcmproof::Error>(())
//! ```
//!
//! dcmproof is a verification tool. It is not a medical device and must not be used for diagnosis.

mod declaration;
mod error;
mod fingerprint;
mod image;
mod pixels;
mod report;

pub use error::Error;
pub use image::ImageSummary;
pub use pixels::{Difference, SampleLocation};
pub use report::{Finding, Report, Verdict, compare_files};

/// Runs the Rust examples of the README as doctests, so that they keep compiling.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
