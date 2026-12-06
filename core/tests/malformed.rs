//! Files whose attributes cannot describe an image: dcmproof must return an error, never panic, and never call two
//! different files identical.

mod support;

use dcmproof::{Error, Verdict, compare_files};
use dicom_core::PrimitiveValue;
use support::Image;

fn bytes(values: &[u8]) -> PrimitiveValue {
    PrimitiveValue::from(values.to_vec())
}

#[test]
fn a_valid_synthetic_image_is_identical_to_itself() {
    let path = Image::gray([0, 1000, 2000, 4095]).write("valid.dcm");
    assert_eq!(compare_files(&path, &path).unwrap().verdict, Verdict::Identical { samples: 4 });
}

#[test]
fn dimensions_whose_product_overflows_are_an_error() {
    // 32768 x 32768 x 2^30 frames x 16 samples per pixel = 2^64 samples: on 64 bits, an unchecked product wraps to 0,
    // and two files with different pixel data were reported identical.
    let huge = Image {
        rows: 32768,
        columns: 32768,
        frames: Some("1073741824"),
        samples_per_pixel: 16,
        planar_configuration: Some(0),
        photometric_interpretation: "RGB",
        bits_allocated: 8,
        bits_stored: 8,
        signed: false,
        pixel_data: bytes(&[1, 2, 3, 4]),
    };
    let original = huge.write("overflow_original.dcm");
    let converted = Image { pixel_data: bytes(&[9, 9, 9, 9]), ..huge }.write("overflow_converted.dcm");
    let error = compare_files(original, converted).unwrap_err();
    assert!(matches!(error, Error::InvalidAttributes { .. }), "{error}");
}

#[test]
fn an_image_without_rows_and_columns_is_an_error() {
    // Comparing no sample proves nothing: such files were reported identical whatever their pixel data.
    let empty = Image {
        rows: 0,
        columns: 0,
        bits_allocated: 8,
        bits_stored: 8,
        pixel_data: bytes(&[1, 2]),
        ..Image::gray([0; 4])
    };
    let original = empty.write("empty_original.dcm");
    let converted = Image { pixel_data: bytes(&[3, 4]), ..empty }.write("empty_converted.dcm");
    let error = compare_files(original, converted).unwrap_err();
    assert!(matches!(error, Error::InvalidAttributes { .. }), "{error}");
}

#[test]
fn color_planes_without_rows_are_an_error_not_a_panic() {
    let path = Image {
        rows: 0,
        samples_per_pixel: 3,
        planar_configuration: Some(1),
        photometric_interpretation: "RGB",
        bits_allocated: 8,
        bits_stored: 8,
        pixel_data: bytes(&[0, 0]),
        ..Image::gray([0; 4])
    }
    .write("planar_without_rows.dcm");
    let error = compare_files(&path, &path).unwrap_err();
    assert!(matches!(error, Error::InvalidAttributes { .. }), "{error}");
}

#[test]
fn bits_stored_0_is_an_error() {
    let path = Image { bits_stored: 0, signed: true, ..Image::gray([1, 2, 3, 4]) }.write("bits_stored_0.dcm");
    let error = compare_files(&path, &path).unwrap_err();
    assert!(matches!(error, Error::InvalidAttributes { .. }), "{error}");
}

#[test]
fn bits_stored_above_bits_allocated_is_an_error() {
    // DICOM PS3.5, section 8.1.1: "Bits Stored (0028,0101) shall never be larger than Bits Allocated (0028,0100)".
    let path = Image { bits_stored: 17, ..Image::gray([1, 2, 3, 4]) }.write("bits_stored_17.dcm");
    let error = compare_files(&path, &path).unwrap_err();
    assert!(matches!(error, Error::InvalidAttributes { .. }), "{error}");
}

#[test]
fn pixel_data_shorter_than_announced_is_an_error() {
    let path = Image { rows: 4, columns: 4, ..Image::gray([1, 2, 3, 4]) }.write("short_pixel_data.dcm");
    let error = compare_files(&path, &path).unwrap_err();
    assert!(matches!(error, Error::InvalidPixelData { .. }), "{error}");
}
