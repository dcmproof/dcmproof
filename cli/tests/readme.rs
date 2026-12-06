//! Runs the command-line examples of the README and checks that their output is still the one shown.

use std::path::Path;
use std::process::Command;

/// The output shown in the README after `$ <command>`, up to the end of the code block.
fn readme_output(command: &str) -> String {
    let readme = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md")).unwrap();
    let start = readme.find(&format!("$ {command}\n")).unwrap_or_else(|| panic!("`$ {command}` not in the README"));
    let after = &readme[start + command.len() + 3..];
    after[..after.find("```").unwrap()].to_owned()
}

/// Runs `dcmproof compare` in the folder of the test files, with the file names as written in the README.
fn run(original: &str, converted: &str) -> (String, i32) {
    let original_path = dicom_test_files::path(&format!("pydicom/{original}")).unwrap();
    dicom_test_files::path(&format!("pydicom/{converted}")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_dcmproof"))
        .args(["compare", original, converted])
        .current_dir(original_path.parent().unwrap())
        .output()
        .unwrap();
    (String::from_utf8(output.stdout).unwrap(), output.status.code().unwrap())
}

#[test]
fn readme_lossless_example() {
    let (stdout, code) = run("MR_small.dcm", "MR_small_RLE.dcm");
    assert_eq!(stdout, readme_output("dcmproof compare MR_small.dcm MR_small_RLE.dcm"));
    assert_eq!(code, 0);
}

#[test]
fn readme_lossy_example() {
    let (stdout, code) = run("SC_rgb.dcm", "SC_rgb_jpeg_dcmtk.dcm");
    assert_eq!(stdout, readme_output("dcmproof compare SC_rgb.dcm SC_rgb_jpeg_dcmtk.dcm"));
    assert_eq!(code, 3);
}

#[test]
fn readme_undeclared_loss_example() {
    let (stdout, code) = run("SC_rgb_jpeg_dcmtk.dcm", "SC_rgb.dcm");
    assert_eq!(stdout, readme_output("dcmproof compare SC_rgb_jpeg_dcmtk.dcm SC_rgb.dcm"));
    assert_eq!(code, 4);
}
