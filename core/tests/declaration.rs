//! How a loss is declared: Lossy Image Compression (0028,2110) and the transfer syntaxes that are always lossy.
//!
//! The files are copies of a JPEG Baseline file of the pydicom test set (MIT), whose Lossy Image Compression the
//! tests remove or change, and lossless copies of it decoded by dicom-rs.

use std::path::PathBuf;

use dcmproof::{Finding, Verdict, compare_files};
use dicom_core::{DataElement, PrimitiveValue, VR};
use dicom_dictionary_std::tags;
use dicom_object::{DefaultDicomObject, open_file};
use dicom_pixeldata::Transcode;
use dicom_transfer_syntax_registry::entries::EXPLICIT_VR_LITTLE_ENDIAN;

const ORIGINAL: &str = "pydicom/SC_rgb.dcm";
const JPEG_BASELINE: &str = "pydicom/SC_rgb_jpeg_dcmtk.dcm";

fn path(name: &str) -> PathBuf {
    dicom_test_files::path(name).unwrap_or_else(|error| panic!("cannot fetch {name}: {error:?}"))
}

/// Writes `object` with Lossy Image Compression set to `flag`, or without it, and returns its path.
fn write_with_flag(mut object: DefaultDicomObject, flag: Option<&str>, name: &str) -> PathBuf {
    object.remove_element(tags::LOSSY_IMAGE_COMPRESSION);
    if let Some(flag) = flag {
        object.put(DataElement::new(tags::LOSSY_IMAGE_COMPRESSION, VR::CS, PrimitiveValue::from(flag)));
    }
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    object.write_to_file(&path).unwrap();
    path
}

/// The JPEG Baseline file with Lossy Image Compression set to `flag`, or without it.
fn jpeg_baseline(flag: Option<&str>, name: &str) -> PathBuf {
    write_with_flag(open_file(path(JPEG_BASELINE)).unwrap(), flag, name)
}

/// A lossless copy of the JPEG Baseline file, in Explicit VR Little Endian, with Lossy Image Compression set to
/// `flag`, or without it.
fn decompressed(flag: Option<&str>, name: &str) -> PathBuf {
    let mut object = open_file(path(JPEG_BASELINE)).unwrap();
    object.transcode(&EXPLICIT_VR_LITTLE_ENDIAN.erased()).unwrap();
    write_with_flag(object, flag, name)
}

#[test]
fn jpeg_baseline_without_lossy_image_compression_is_a_declared_loss() {
    // DICOM PS3.6, table A-1: the name of the transfer syntax announces the loss. The missing attribute is reported.
    let report = compare_files(path(ORIGINAL), jpeg_baseline(None, "jpeg_baseline_no_flag.dcm")).unwrap();
    assert!(matches!(report.verdict, Verdict::DeclaredLoss { .. }), "{:?}", report.verdict);
    assert_eq!(report.findings, vec![Finding::LossyFlagMissing { converted_value: None }]);
}

#[test]
fn jpeg_baseline_marked_00_is_an_undeclared_loss() {
    // DICOM PS3.3, section C.7.6.1.1.5: "00" says that the image has not been subjected to lossy compression.
    let report = compare_files(path(ORIGINAL), jpeg_baseline(Some("00"), "jpeg_baseline_flag_00.dcm")).unwrap();
    assert!(matches!(report.verdict, Verdict::UndeclaredLoss { .. }), "{:?}", report.verdict);
    assert_eq!(report.findings, vec![Finding::LossyFlagMissing { converted_value: Some("00".to_owned()) }]);
}

#[test]
fn a_lossy_image_stored_losslessly_without_the_mark_is_reported() {
    // The original is lossy but does not say so; its lossless copy keeps the values and loses every trace of the
    // lossy compression (DICOM PS3.3, section C.7.6.1.1.5).
    let original = jpeg_baseline(None, "history_original.dcm");
    let converted = decompressed(None, "history_converted.dcm");
    let report = compare_files(original, converted).unwrap();
    assert_eq!(report.verdict, Verdict::Identical { samples: 30000 });
    assert_eq!(report.findings, vec![Finding::LossyFlagMissing { converted_value: None }]);
}

#[test]
fn a_lossy_image_stored_losslessly_with_the_mark_has_no_finding() {
    let report = compare_files(path(JPEG_BASELINE), decompressed(Some("01"), "kept_mark.dcm")).unwrap();
    assert_eq!(report.verdict, Verdict::Identical { samples: 30000 });
    assert_eq!(report.findings, Vec::<Finding>::new());
}

#[test]
fn a_mark_removed_by_a_lossless_conversion_is_a_reset() {
    // DICOM PS3.3, section C.7.6.1.1.5: once set to "01", Lossy Image Compression must not be reset.
    let report = compare_files(path(JPEG_BASELINE), decompressed(None, "removed_mark.dcm")).unwrap();
    assert_eq!(report.verdict, Verdict::Identical { samples: 30000 });
    assert_eq!(report.findings, vec![Finding::LossyFlagReset { converted_value: None }]);
}
