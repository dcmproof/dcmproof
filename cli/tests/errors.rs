//! What the command line prints when a file cannot be compared.

use std::process::Command;

#[test]
fn an_error_is_printed_with_its_causes() {
    // The RLE decoder of dicom-rs supports Bits Allocated 8 and 16 only: the reason is two causes deep.
    let original = dicom_test_files::path("pydicom/SC_rgb_32bit.dcm").unwrap();
    dicom_test_files::path("pydicom/SC_rgb_rle_32bit.dcm").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_dcmproof"))
        .args(["compare", "SC_rgb_32bit.dcm", "SC_rgb_rle_32bit.dcm"])
        .current_dir(original.parent().unwrap())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "error: cannot decode the pixel data of SC_rgb_rle_32bit.dcm: Could not decode pixel data\n  caused by: \
         BitsAllocated other than 8 or 16 is not supported\n"
    );
    assert_eq!(output.stdout, b"");
    assert_eq!(output.status.code(), Some(1));
}
