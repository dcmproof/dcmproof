//! Comparisons of real file pairs from the pydicom test set (MIT), downloaded on first use by `dicom-test-files`.
//!
//! Each pair is an original and a version of it in another transfer syntax. The expected verdicts come from running
//! dcmproof on the files, and agree with what the files are documented to be.

use dcmproof::{Finding, Verdict, compare_files};

fn path(name: &str) -> std::path::PathBuf {
    dicom_test_files::path(name).unwrap_or_else(|error| panic!("cannot fetch {name}: {error:?}"))
}

fn verdict(original: &str, converted: &str) -> Verdict {
    compare_files(path(original), path(converted)).unwrap().verdict
}

#[test]
fn rle_is_lossless() {
    assert_eq!(verdict("pydicom/MR_small.dcm", "pydicom/MR_small_RLE.dcm"), Verdict::Identical { samples: 4096 });
}

#[test]
fn byte_order_does_not_change_the_values() {
    assert_eq!(verdict("pydicom/MR_small.dcm", "pydicom/MR_small_bigendian.dcm"), Verdict::Identical { samples: 4096 });
}

#[test]
fn jpeg_2000_is_not_decoded_yet() {
    // No JPEG 2000 / HTJ2K decoder is enabled in this version (see docs/architecture.md): the file is reported as
    // not decodable rather than compared. When a decoder is added, this test becomes "JPEG 2000 lossless is lossless".
    let error = compare_files(path("pydicom/MR_small.dcm"), path("pydicom/MR_small_jp2klossless.dcm")).unwrap_err();
    assert!(matches!(error, dcmproof::Error::Decode { .. }), "{error}");
}

#[test]
fn rle_keeps_rgb_pixels() {
    assert_eq!(verdict("pydicom/SC_rgb.dcm", "pydicom/SC_rgb_rle.dcm"), Verdict::Identical { samples: 30000 });
}

#[test]
fn rle_keeps_every_frame() {
    assert_eq!(
        verdict("pydicom/SC_rgb_2frame.dcm", "pydicom/SC_rgb_rle_2frame.dcm"),
        Verdict::Identical { samples: 60000 }
    );
}

#[test]
fn rle_keeps_16_bit_samples() {
    assert_eq!(
        verdict("pydicom/SC_rgb_16bit.dcm", "pydicom/SC_rgb_rle_16bit.dcm"),
        Verdict::Identical { samples: 30000 }
    );
}

#[test]
fn byte_order_does_not_change_32_bit_values() {
    assert_eq!(
        verdict("pydicom/SC_rgb_32bit.dcm", "pydicom/SC_rgb_expb_32bit.dcm"),
        Verdict::Identical { samples: 30000 }
    );
}

#[test]
fn rle_with_32_bit_samples_is_not_decoded_yet() {
    // The RLE decoder of dicom-rs 0.10 supports Bits Allocated 8 and 16 only.
    let error = compare_files(path("pydicom/SC_rgb_32bit.dcm"), path("pydicom/SC_rgb_rle_32bit.dcm")).unwrap_err();
    assert!(matches!(error, dcmproof::Error::Decode { .. }), "{error}");
}

#[test]
fn identical_files_have_the_same_pixel_fingerprint() {
    let report = compare_files(path("pydicom/MR_small.dcm"), path("pydicom/MR_small_RLE.dcm")).unwrap();
    assert_eq!(report.original.pixel_fingerprint, report.converted.pixel_fingerprint);
    assert!(report.original.pixel_fingerprint.starts_with("v1:sha256:"), "{}", report.original.pixel_fingerprint);
    assert_eq!(report.original.pixel_fingerprint.len(), "v1:sha256:".len() + 64);
}

#[test]
fn different_images_are_incomparable() {
    let Verdict::Incomparable { reason } = verdict("pydicom/CT_small.dcm", "pydicom/SC_rgb.dcm") else {
        panic!("a CT slice and an RGB image cannot be compared sample by sample");
    };
    assert!(reason.contains("samples per pixel 1 in the original, 3 in the converted file"), "{reason}");
}

#[test]
fn a_file_compared_with_itself_has_no_finding() {
    let report = compare_files(path("pydicom/CT_small.dcm"), path("pydicom/CT_small.dcm")).unwrap();
    assert_eq!(report.verdict, Verdict::Identical { samples: 16384 });
    assert_eq!(report.findings, Vec::<Finding>::new());
}

#[test]
fn a_missing_file_is_an_error() {
    let error = compare_files("does-not-exist.dcm", path("pydicom/CT_small.dcm")).unwrap_err();
    assert!(matches!(error, dcmproof::Error::Read { .. }), "{error}");
}

#[test]
fn jpeg_lossless_is_lossless() {
    assert_eq!(verdict("pydicom/SC_rgb.dcm", "pydicom/SC_rgb_jpeg_gdcm.dcm"), Verdict::Identical { samples: 30000 });
}

// The values below come from the JPEG decoder used by dicom-rs (jpeg-decoder). Another JPEG Baseline decoder may
// round differently by 1: this is why a lossy source is decoded with the same decoder as the converter.

#[test]
fn jpeg_baseline_is_a_declared_loss() {
    let Verdict::DeclaredLoss { difference } = verdict("pydicom/SC_rgb.dcm", "pydicom/SC_rgb_jpeg_dcmtk.dcm") else {
        panic!("JPEG Baseline with Lossy Image Compression 01 is a declared loss");
    };
    assert_eq!(difference.differing_samples, 10300);
    assert_eq!(difference.max_abs_difference, 6);
}

#[test]
fn a_stronger_jpeg_compression_loses_more() {
    let Verdict::DeclaredLoss { difference } = verdict("pydicom/SC_rgb.dcm", "pydicom/SC_rgb_jpeg_lossy_gdcm.dcm")
    else {
        panic!("JPEG Baseline with Lossy Image Compression 01 is a declared loss");
    };
    assert_eq!(difference.max_abs_difference, 75);
}

#[test]
fn a_lossy_file_passed_off_as_uncompressed_is_an_undeclared_loss() {
    // Reverse pair: the JPEG Baseline file plays the original, the uncompressed file the converted one, which
    // declares nothing. The values differ and the Lossy Image Compression flag was reset.
    let report = compare_files(path("pydicom/SC_rgb_jpeg_dcmtk.dcm"), path("pydicom/SC_rgb.dcm")).unwrap();
    assert!(matches!(report.verdict, Verdict::UndeclaredLoss { .. }), "{:?}", report.verdict);
    assert_eq!(report.findings, vec![Finding::LossyFlagReset { converted_value: None }]);
}
