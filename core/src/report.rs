//! The comparison of two files and its outcome: the verdict and the findings.

use std::path::Path;

use serde::Serialize;

use crate::declaration;
use crate::error::Error;
use crate::image::{self, ImageSummary};
use crate::pixels::{self, Difference};

/// The outcome of a comparison between an original file and its converted version.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The version of dcmproof that produced the report.
    pub dcmproof_version: &'static str,
    /// What was read from the original file.
    pub original: ImageSummary,
    /// What was read from the converted file.
    pub converted: ImageSummary,
    /// What the conversion did to the pixels.
    pub verdict: Verdict,
    /// Problems found besides the verdict, in the metadata or in the values.
    pub findings: Vec<Finding>,
}

/// What the conversion did to the pixels.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Verdict {
    /// Every sample has the same value in both files.
    Identical {
        /// Number of samples compared.
        samples: u64,
    },
    /// The values differ, and the converted file declares a lossy compression: its transfer syntax is not a
    /// lossless-only one, its Lossy Image Compression (0028,2110) is not "00", and either that attribute is "01" or
    /// the transfer syntax is always lossy, like JPEG Baseline.
    DeclaredLoss {
        /// How the values differ.
        difference: Difference,
    },
    /// The values differ, but the converted file does not declare a lossy compression: it presents itself as lossless
    /// (lossless-only transfer syntax, or Lossy Image Compression "00"), or says nothing while its transfer syntax can
    /// be lossless. This is the case to catch first: a conversion presented as lossless that is not.
    UndeclaredLoss {
        /// How the values differ.
        difference: Difference,
    },
    /// The two files do not hold the same image shape, so their values cannot be compared one to one.
    Incomparable {
        /// What differs.
        reason: String,
    },
}

/// A problem found besides the verdict.
///
/// New findings may be added in a minor version: match them with a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Finding {
    /// The original declares a lossy compression and the converted file no longer does. DICOM PS3.3, section
    /// C.7.6.1.1.5: once set to "01", Lossy Image Compression must not be reset.
    LossyFlagReset {
        /// Lossy Image Compression of the converted file, if present.
        converted_value: Option<String>,
    },
    /// The converted file uses a transfer syntax that is always lossy, or comes from an original that does, and its
    /// Lossy Image Compression is not "01". DICOM PS3.3, section C.7.6.1.1.5: an image that has been subjected to
    /// lossy compression is marked "01", and keeps the mark when it is later stored losslessly. Without it, a lossy
    /// image recompressed losslessly looks as if it had never been degraded.
    LossyFlagMissing {
        /// Lossy Image Compression of the converted file, if present.
        converted_value: Option<String>,
    },
    /// Samples of the original need more bits than its Bits Stored announces. A converter that trusts Bits Stored
    /// loses them.
    OriginalExceedsBitsStored {
        /// Number of such samples.
        samples: u64,
    },
    /// Samples of the converted file need more bits than its Bits Stored announces.
    ConvertedExceedsBitsStored {
        /// Number of such samples.
        samples: u64,
    },
}

/// Compares the pixels of an original DICOM file and of its converted version.
///
/// Both files are decoded, then compared value by value. A difference is not an error: it is reported in the
/// [`Verdict`]. An error means that a file could not be read or decoded.
///
/// # Errors
///
/// Returns an [`Error`] when a file is not a readable DICOM file, when its pixel data cannot be decoded (no decoder
/// for its transfer syntax, corrupted data), when its attributes cannot describe an image (no sample, Bits Stored
/// out of range), or when its sample size is not supported.
pub fn compare_files(original: impl AsRef<Path>, converted: impl AsRef<Path>) -> Result<Report, Error> {
    let original = image::load(original.as_ref())?;
    let converted = image::load(converted.as_ref())?;

    let mut findings = Vec::new();
    let original_flag = original.summary.lossy_image_compression.as_deref();
    let converted_flag = converted.summary.lossy_image_compression.as_deref();
    if !declaration::declares_lossy(converted_flag) {
        let converted_value = converted.summary.lossy_image_compression.clone();
        if declaration::declares_lossy(original_flag) {
            findings.push(Finding::LossyFlagReset { converted_value });
        } else if declaration::is_lossy_only(&original.summary.transfer_syntax_uid)
            || declaration::is_lossy_only(&converted.summary.transfer_syntax_uid)
        {
            findings.push(Finding::LossyFlagMissing { converted_value });
        }
    }

    let verdict = match incomparable_reason(&original.summary, &converted.summary) {
        Some(reason) => Verdict::Incomparable { reason },
        None => {
            let total = original.total_samples;
            let exceeding = pixels::count_exceeding_bits_stored(&original.samples, original.layout, total);
            if exceeding > 0 {
                findings.push(Finding::OriginalExceedsBitsStored { samples: exceeding });
            }
            let exceeding = pixels::count_exceeding_bits_stored(&converted.samples, converted.layout, total);
            if exceeding > 0 {
                findings.push(Finding::ConvertedExceedsBitsStored { samples: exceeding });
            }
            match pixels::compare(
                (&original.samples, original.layout),
                (&converted.samples, converted.layout),
                original.geometry(),
                total,
            ) {
                None => Verdict::Identical { samples: total as u64 },
                Some(difference)
                    if declaration::declares_loss(&converted.summary.transfer_syntax_uid, converted_flag) =>
                {
                    Verdict::DeclaredLoss { difference }
                }
                Some(difference) => Verdict::UndeclaredLoss { difference },
            }
        }
    };

    Ok(Report {
        dcmproof_version: env!("CARGO_PKG_VERSION"),
        original: original.summary,
        converted: converted.summary,
        verdict,
        findings,
    })
}

/// Why two images cannot be compared sample by sample, if they cannot.
fn incomparable_reason(original: &ImageSummary, converted: &ImageSummary) -> Option<String> {
    let differences: Vec<String> = [
        ("rows", original.rows.to_string(), converted.rows.to_string()),
        ("columns", original.columns.to_string(), converted.columns.to_string()),
        ("frames", original.frames.to_string(), converted.frames.to_string()),
        ("samples per pixel", original.samples_per_pixel.to_string(), converted.samples_per_pixel.to_string()),
        (
            "photometric interpretation",
            original.photometric_interpretation.clone(),
            converted.photometric_interpretation.clone(),
        ),
    ]
    .into_iter()
    .filter(|(_, a, b)| a != b)
    .map(|(name, a, b)| format!("{name} {a} in the original, {b} in the converted file"))
    .collect();
    (!differences.is_empty()).then(|| differences.join("; "))
}
