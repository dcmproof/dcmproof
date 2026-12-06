//! The pixel fingerprint follows the comparison: the same fingerprint if and only if the verdict is identical.

mod support;

use dcmproof::{Report, Verdict, compare_files};
use dicom_core::PrimitiveValue;
use support::Image;

fn compare(original: Image, converted: Image, name: &str) -> Report {
    let original = original.write(&format!("{name}_original.dcm"));
    let converted = converted.write(&format!("{name}_converted.dcm"));
    compare_files(original, converted).unwrap()
}

fn same_fingerprint(report: &Report) -> bool {
    report.original.pixel_fingerprint == report.converted.pixel_fingerprint
}

#[test]
fn an_image_turned_into_a_negative_changes_the_fingerprint() {
    // DICOM PS3.3, section C.7.6.3.1.2: MONOCHROME1 displays the minimum value as white, MONOCHROME2 as black.
    let image = Image::gray([0, 1000, 2000, 4095]);
    let negative = Image { photometric_interpretation: "MONOCHROME1", ..image.clone() };
    let report = compare(image, negative, "negative");
    assert!(matches!(report.verdict, Verdict::Incomparable { .. }), "{:?}", report.verdict);
    assert!(!same_fingerprint(&report));
}

#[test]
fn the_same_values_in_another_shape_change_the_fingerprint() {
    let image = Image::gray([0, 1000, 2000, 4095]);
    let one_row = Image { rows: 1, columns: 4, ..image.clone() };
    let report = compare(image, one_row, "shape");
    assert!(matches!(report.verdict, Verdict::Incomparable { .. }), "{:?}", report.verdict);
    assert!(!same_fingerprint(&report));
}

#[test]
fn the_same_bytes_read_with_another_sign_change_the_fingerprint() {
    // 0xFFFF is -1 when Pixel Representation is 1, 65535 when it is 0.
    let signed = Image { bits_stored: 16, signed: true, ..Image::gray([0xFFFF, 0x8000, 1, 2]) };
    let unsigned = Image { signed: false, ..signed.clone() };
    let report = compare(signed, unsigned, "sign");
    assert!(matches!(report.verdict, Verdict::UndeclaredLoss { .. }), "{:?}", report.verdict);
    assert!(!same_fingerprint(&report));
}

#[test]
fn the_same_values_with_another_bits_allocated_keep_the_fingerprint() {
    let eight = Image {
        bits_allocated: 8,
        bits_stored: 8,
        pixel_data: PrimitiveValue::from(vec![0u8, 10, 20, 255]),
        ..Image::gray([0; 4])
    };
    let sixteen = Image { bits_stored: 8, ..Image::gray([0, 10, 20, 255]) };
    let report = compare(eight, sixteen, "bits_allocated");
    assert_eq!(report.verdict, Verdict::Identical { samples: 4 });
    assert!(same_fingerprint(&report));
}
