//! Errors returned when a file cannot be read, decoded or compared.

use std::path::PathBuf;

/// The source of an error raised by a dependency (DICOM parsing, pixel decoding).
type Source = Box<dyn std::error::Error + Send + Sync>;

/// Why a comparison could not be carried out.
///
/// A difference between the pixels is not an error: it is a [`Verdict`](crate::Verdict).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The file is not a readable DICOM file.
    #[error("cannot read the DICOM file {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: Source,
    },

    /// The pixel data could not be decoded, for example because its transfer syntax has no decoder.
    #[error("cannot decode the pixel data of {path}: {source}")]
    Decode {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: Source,
    },

    /// The attributes that describe the pixels cannot hold an image: no sample, dimensions too large to address, or
    /// Bits Stored outside 1 to Bits Allocated (DICOM PS3.5, section 8.1.1).
    #[error("invalid image attributes in {path}: {reason}")]
    InvalidAttributes {
        /// The file.
        path: PathBuf,
        /// What is invalid.
        reason: String,
    },

    /// The decoded pixel data does not match what the attributes of the file announce.
    #[error("invalid pixel data in {path}: {reason}")]
    InvalidPixelData {
        /// The file.
        path: PathBuf,
        /// What does not match.
        reason: String,
    },

    /// The file uses a sample size that dcmproof does not compare yet.
    #[error("{path}: Bits Allocated {bits_allocated} is not supported (8, 16 or 32 only)")]
    UnsupportedBitsAllocated {
        /// The file.
        path: PathBuf,
        /// The value of Bits Allocated (0028,0100).
        bits_allocated: u16,
    },
}
