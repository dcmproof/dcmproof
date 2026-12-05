//! What a file declares about lossy compression: its transfer syntax and its Lossy Image Compression attribute.

/// A transfer syntax known to dcmproof: its UID, its name, and whether it can only carry lossless pixel data.
struct TransferSyntax {
    uid: &'static str,
    name: &'static str,
    lossless_only: bool,
}

/// The transfer syntaxes of DICOM PS3.5 (section 10 and annex A.4) that dcmproof knows by name.
///
/// `lossless_only` is true for the native encodings and for the compressions that cannot lose information. It is
/// false for JPEG Baseline and Extended, JPEG-LS near-lossless, JPEG 2000 and HTJ2K without the "Lossless Only"
/// restriction, JPEG XL and video.
const TRANSFER_SYNTAXES: &[TransferSyntax] = &[
    TransferSyntax { uid: "1.2.840.10008.1.2", name: "Implicit VR Little Endian", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.1", name: "Explicit VR Little Endian", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.1.99", name: "Deflated Explicit VR Little Endian", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.2", name: "Explicit VR Big Endian", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.50", name: "JPEG Baseline (Process 1)", lossless_only: false },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.51", name: "JPEG Extended (Process 2 & 4)", lossless_only: false },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.57", name: "JPEG Lossless (Process 14)", lossless_only: true },
    TransferSyntax {
        uid: "1.2.840.10008.1.2.4.70",
        name: "JPEG Lossless (Process 14, Selection Value 1)",
        lossless_only: true,
    },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.80", name: "JPEG-LS Lossless", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.81", name: "JPEG-LS Near-Lossless", lossless_only: false },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.90", name: "JPEG 2000 (Lossless Only)", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.91", name: "JPEG 2000", lossless_only: false },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.110", name: "JPEG XL Lossless", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.111", name: "JPEG XL JPEG Recompression", lossless_only: true },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.112", name: "JPEG XL", lossless_only: false },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.201", name: "HTJ2K (Lossless Only)", lossless_only: true },
    TransferSyntax {
        uid: "1.2.840.10008.1.2.4.202",
        name: "HTJ2K with RPCL Options (Lossless Only)",
        lossless_only: true,
    },
    TransferSyntax { uid: "1.2.840.10008.1.2.4.203", name: "HTJ2K", lossless_only: false },
    TransferSyntax { uid: "1.2.840.10008.1.2.5", name: "RLE Lossless", lossless_only: true },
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
    find(uid).is_some_and(|ts| ts.lossless_only)
}

/// Whether the value of Lossy Image Compression (0028,2110) declares a lossy compression.
///
/// DICOM PS3.3, section C.7.6.1.1.5: "01" means the image has been subjected to lossy compression, "00" that it has
/// not. Once set to "01", the value must not be reset to "00".
pub(crate) fn declares_lossy(lossy_image_compression: Option<&str>) -> bool {
    lossy_image_compression == Some("01")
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
    fn only_01_declares_a_lossy_compression() {
        // DICOM PS3.3, section C.7.6.1.1.5
        assert!(declares_lossy(Some("01")));
        assert!(!declares_lossy(Some("00")));
        assert!(!declares_lossy(None));
    }
}
