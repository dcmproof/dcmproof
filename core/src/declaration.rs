//! What a file declares about lossy compression: its transfer syntax and its Lossy Image Compression attribute.

/// What a transfer syntax says about the loss of information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compression {
    /// Can only carry lossless pixel data: native encodings and lossless compressions.
    LosslessOnly,
    /// Always lossy: the name the standard gives it says so (DICOM PS3.6, table A-1).
    LossyOnly,
    /// Lossless or lossy, depending on how the data was encoded: only Lossy Image Compression tells.
    Either,
}

/// A transfer syntax known to dcmproof: its UID, its name, and what it says about the loss of information.
struct TransferSyntax {
    uid: &'static str,
    name: &'static str,
    compression: Compression,
}

use Compression::{Either, LosslessOnly, LossyOnly};

/// The transfer syntaxes of DICOM PS3.5 (section 10 and annex A.4) that dcmproof knows by name.
///
/// The lossy-only ones are named so by DICOM PS3.6, table A-1: "JPEG Baseline (Process 1): Default Transfer Syntax
/// for Lossy JPEG 8 Bit Image Compression", "JPEG Extended (Process 2 & 4): Default Transfer Syntax for Lossy JPEG 12
/// Bit Image Compression (Process 4 only)" and "JPEG-LS Lossy (Near-Lossless) Image Compression". JPEG 2000, HTJ2K
/// and JPEG XL without the "Lossless Only" restriction can be either.
const TRANSFER_SYNTAXES: &[TransferSyntax] = &[
    TransferSyntax { uid: "1.2.840.10008.1.2", name: "Implicit VR Little Endian", compression: LosslessOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.1", name: "Explicit VR Little Endian", compression: LosslessOnly },
    TransferSyntax {
        uid: "1.2.840.10008.1.2.1.99",
        name: "Deflated Explicit VR Little Endian",
        compression: LosslessOnly,
    },
    TransferSyntax { uid: "1.2.840.10008.1.2.2", name: "Explicit VR Big Endian", compression: LosslessOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.50", name: "JPEG Baseline (Process 1)", compression: LossyOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.51", name: "JPEG Extended (Process 2 & 4)", compression: LossyOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.57", name: "JPEG Lossless (Process 14)", compression: LosslessOnly },
    TransferSyntax {
        uid: "1.2.840.10008.1.2.4.70",
        name: "JPEG Lossless (Process 14, Selection Value 1)",
        compression: LosslessOnly,
    },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.80", name: "JPEG-LS Lossless", compression: LosslessOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.81", name: "JPEG-LS Lossy (Near-Lossless)", compression: LossyOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.90", name: "JPEG 2000 (Lossless Only)", compression: LosslessOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.91", name: "JPEG 2000", compression: Either },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.110", name: "JPEG XL Lossless", compression: LosslessOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.111", name: "JPEG XL JPEG Recompression", compression: LosslessOnly },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.112", name: "JPEG XL", compression: Either },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.201", name: "HTJ2K (Lossless Only)", compression: LosslessOnly },
    TransferSyntax {
        uid: "1.2.840.10008.1.2.4.202",
        name: "HTJ2K with RPCL Options (Lossless Only)",
        compression: LosslessOnly,
    },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.203", name: "HTJ2K", compression: Either },
    TransferSyntax { uid: "1.2.840.10008.1.2.5", name: "RLE Lossless", compression: LosslessOnly },
];

fn find(uid: &str) -> Option<&'static TransferSyntax> {
    TRANSFER_SYNTAXES.iter().find(|ts| ts.uid == uid)
}

/// The name of a transfer syntax, when dcmproof knows it.
pub(crate) fn transfer_syntax_name(uid: &str) -> Option<&'static str> {
    find(uid).map(|ts| ts.name)
}

/// Whether a transfer syntax can only carry lossless pixel data (DICOM PS3.5, section 10).
///
/// An unknown transfer syntax is not considered lossless-only.
pub(crate) fn is_lossless_only(uid: &str) -> bool {
    find(uid).is_some_and(|ts| ts.compression == LosslessOnly)
}

/// Whether a transfer syntax is always lossy (DICOM PS3.6, table A-1).
///
/// An unknown transfer syntax is not considered lossy-only.
pub(crate) fn is_lossy_only(uid: &str) -> bool {
    find(uid).is_some_and(|ts| ts.compression == LossyOnly)
}

/// Whether the value of Lossy Image Compression (0028,2110) declares a lossy compression.
///
/// DICOM PS3.3, section C.7.6.1.1.5: "01" means the image has been subjected to lossy compression, "00" that it has
/// not. Once set to "01", the value must not be reset to "00".
pub(crate) fn declares_lossy(lossy_image_compression: Option<&str>) -> bool {
    lossy_image_compression == Some("01")
}

/// Whether a file whose values differ from the original declares that loss.
///
/// - A lossless-only transfer syntax never declares a loss: it presents the file as lossless.
/// - Lossy Image Compression "00" says that the image has not been subjected to lossy compression (DICOM PS3.3,
///   section C.7.6.1.1.5): the file presents itself as lossless.
/// - Otherwise, Lossy Image Compression "01" declares the loss, and so does a lossy-only transfer syntax, whose name
///   announces it (DICOM PS3.6, table A-1), even when the attribute, which is Type 3 in the General Image Module, is
///   absent.
/// - A transfer syntax that can be either (JPEG 2000, HTJ2K, JPEG XL) declares nothing by itself.
pub(crate) fn declares_loss(transfer_syntax_uid: &str, lossy_image_compression: Option<&str>) -> bool {
    !is_lossless_only(transfer_syntax_uid)
        && lossy_image_compression != Some("00")
        && (declares_lossy(lossy_image_compression) || is_lossy_only(transfer_syntax_uid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn htj2k_lossless_only_syntaxes_are_lossless_only_and_the_free_one_is_not() {
        // DICOM PS3.5, section 10.18
        assert!(is_lossless_only("1.2.840.10008.1.2.4.201"));
        assert!(is_lossless_only("1.2.840.10008.1.2.4.202"));
        assert!(!is_lossless_only("1.2.840.10008.1.2.4.203"));
    }

    #[test]
    fn native_encodings_are_lossless_only() {
        assert!(is_lossless_only("1.2.840.10008.1.2"));
        assert!(is_lossless_only("1.2.840.10008.1.2.1"));
    }

    #[test]
    fn an_unknown_transfer_syntax_is_not_lossless_only() {
        assert!(!is_lossless_only("1.2.3.4"));
        assert_eq!(transfer_syntax_name("1.2.3.4"), None);
    }

    #[test]
    fn the_lossy_only_syntaxes_are_those_the_standard_names_lossy() {
        // DICOM PS3.6, table A-1
        assert!(is_lossy_only("1.2.840.10008.1.2.4.50"));
        assert!(is_lossy_only("1.2.840.10008.1.2.4.51"));
        assert!(is_lossy_only("1.2.840.10008.1.2.4.81"));
        assert!(!is_lossy_only("1.2.840.10008.1.2.4.91"));
        assert!(!is_lossy_only("1.2.840.10008.1.2.4.203"));
        assert!(!is_lossy_only("1.2.840.10008.1.2.4.112"));
        assert!(!is_lossy_only("1.2.840.10008.1.2.4.90"));
        assert!(!is_lossy_only("1.2.3.4"));
    }

    #[test]
    fn a_lossy_only_syntax_declares_the_loss_without_the_attribute() {
        // DICOM PS3.6, table A-1: the name of the transfer syntax announces the loss.
        assert!(declares_loss("1.2.840.10008.1.2.4.50", None));
        assert!(declares_loss("1.2.840.10008.1.2.4.50", Some("01")));
        assert!(declares_loss("1.2.840.10008.1.2.4.81", None));
    }

    #[test]
    fn lossy_image_compression_00_presents_the_file_as_lossless() {
        // DICOM PS3.3, section C.7.6.1.1.5: "00" means the image has not been subjected to lossy compression.
        assert!(!declares_loss("1.2.840.10008.1.2.4.50", Some("00")));
        assert!(!declares_loss("1.2.840.10008.1.2.4.91", Some("00")));
    }

    #[test]
    fn a_syntax_that_can_be_either_needs_lossy_image_compression_01() {
        assert!(declares_loss("1.2.840.10008.1.2.4.91", Some("01")));
        assert!(!declares_loss("1.2.840.10008.1.2.4.91", None));
        assert!(declares_loss("1.2.840.10008.1.2.4.203", Some("01")));
        assert!(!declares_loss("1.2.840.10008.1.2.4.203", None));
    }

    #[test]
    fn a_lossless_only_syntax_never_declares_a_loss() {
        // DICOM PS3.5, section 10: these transfer syntaxes cannot carry lossy data, whatever the attribute says.
        assert!(!declares_loss("1.2.840.10008.1.2.1", Some("01")));
        assert!(!declares_loss("1.2.840.10008.1.2.4.90", Some("01")));
        assert!(!declares_loss("1.2.840.10008.1.2.5", Some("01")));
    }

    #[test]
    fn an_unknown_syntax_declares_a_loss_with_lossy_image_compression_01_only() {
        assert!(declares_loss("1.2.3.4", Some("01")));
        assert!(!declares_loss("1.2.3.4", None));
    }

    #[test]
    fn only_01_declares_a_lossy_compression() {
        // DICOM PS3.3, section C.7.6.1.1.5
        assert!(declares_lossy(Some("01")));
        assert!(!declares_lossy(Some("00")));
        assert!(!declares_lossy(None));
    }
}
