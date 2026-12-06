//! The pixel fingerprint: a SHA-256 of exactly what the comparison looks at, kept in a report to check a file again
//! later without the original.
//!
//! The hashed bytes are a header, then the values. The header gives the version of the format, the shape of the
//! image, its photometric interpretation (the photometric interpretation preceded by its length in bytes) and how
//! the values are written, one line each, and ends with an empty line:
//!
//! ```text
//! dcmproof-pixel-fingerprint-v1
//! rows=2
//! columns=2
//! frames=1
//! samples_per_pixel=1
//! photometric_interpretation=11:MONOCHROME2
//! values=u16le
//!
//! ```
//!
//! The values are those the comparison uses: full width of Bits Allocated, sign-extended when Pixel Representation
//! is 1, in the order frame, row, column, sample. Each is written little-endian in the smallest integer type that
//! holds every value of the image: `u8le`, `u16le`, `u32le` or `u64le` when no value is negative, `i8le`, `i16le`,
//! `i32le` or `i64le` otherwise. The type depends on the values only, so the same values give the same bytes
//! whatever Bits Allocated and Pixel Representation were.
//!
//! Two images therefore have the same fingerprint if and only if the comparison finds them identical, barring a
//! SHA-256 collision.

use sha2::{Digest, Sha256};

use crate::pixels::SampleLayout;

/// The version of the fingerprint format, in the header and at the start of the fingerprint.
const VERSION: u32 = 1;

/// Values encoded at a time when they cannot be hashed in place.
const CHUNK: usize = 1 << 16;

/// What the comparison looks at besides the values.
pub(crate) struct Shape<'a> {
    pub rows: u32,
    pub columns: u32,
    pub frames: u32,
    pub samples_per_pixel: u16,
    pub photometric_interpretation: &'a str,
}

/// How the values are written: the smallest integer type that holds all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Encoding {
    bytes: usize,
    signed: bool,
}

impl Encoding {
    fn for_range(min: i64, max: i64) -> Self {
        let signed = min < 0;
        let fits = |bytes: usize| {
            let bits = bytes as u32 * 8;
            if signed {
                let limit = 1i128 << (bits - 1);
                i128::from(min) >= -limit && i128::from(max) < limit
            } else {
                i128::from(max) < 1i128 << bits
            }
        };
        // Any i64 fits in 8 bytes, signed or not: the search ends there at the latest.
        let bytes = [1, 2, 4].into_iter().find(|&bytes| fits(bytes)).unwrap_or(8);
        Encoding { bytes, signed }
    }

    fn name(self) -> String {
        format!("{}{}le", if self.signed { 'i' } else { 'u' }, self.bytes * 8)
    }
}

/// The header hashed before the values.
fn header(shape: &Shape<'_>, encoding: Encoding) -> String {
    let photometric = shape.photometric_interpretation;
    format!(
        "dcmproof-pixel-fingerprint-v{VERSION}\nrows={}\ncolumns={}\nframes={}\nsamples_per_pixel={}\n\
         photometric_interpretation={}:{photometric}\nvalues={}\n\n",
        shape.rows,
        shape.columns,
        shape.frames,
        shape.samples_per_pixel,
        photometric.len(),
        encoding.name(),
    )
}

/// The fingerprint of an image: `v1:sha256:` followed by 64 lowercase hexadecimal digits.
///
/// `data` is little-endian, interleaved (frame, row, column, sample), and holds `total` samples laid out as `layout`
/// says. `total` is not 0: an image that holds no sample is refused when it is loaded.
pub(crate) fn fingerprint(shape: &Shape<'_>, data: &[u8], layout: SampleLayout, total: usize) -> String {
    let (min, max) = (0..total)
        .map(|index| layout.value(data, index))
        .fold((i64::MAX, i64::MIN), |(min, max), value| (min.min(value), max.max(value)));
    let encoding = Encoding::for_range(min, max);
    let mut hasher = Sha256::new();
    hasher.update(header(shape, encoding));
    if encoding.bytes == layout.bytes {
        // Same width: the little-endian samples are already the encoded values. A signed encoding implies signed
        // samples, and an unsigned encoding of signed samples holds no negative value, whose bytes are the same.
        hasher.update(&data[..total * layout.bytes]);
    } else {
        let mut buffer = Vec::with_capacity(CHUNK * encoding.bytes);
        for start in (0..total).step_by(CHUNK) {
            buffer.clear();
            for index in start..total.min(start + CHUNK) {
                // The low bytes of the two's complement of a value that fits the encoding are its encoding.
                buffer.extend_from_slice(&layout.value(data, index).to_le_bytes()[..encoding.bytes]);
            }
            hasher.update(&buffer);
        }
    }
    format!("v{VERSION}:sha256:{}", hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAY_2X2: Shape<'static> =
        Shape { rows: 2, columns: 2, frames: 1, samples_per_pixel: 1, photometric_interpretation: "MONOCHROME2" };
    const U8: SampleLayout = SampleLayout { bytes: 1, bits_stored: 8, signed: false };
    const U16: SampleLayout = SampleLayout { bytes: 2, bits_stored: 16, signed: false };
    const I16: SampleLayout = SampleLayout { bytes: 2, bits_stored: 16, signed: true };

    fn u16_buffer(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    #[test]
    fn the_values_are_written_in_the_smallest_type_that_holds_them() {
        let name = |min, max| Encoding::for_range(min, max).name();
        assert_eq!(name(0, 255), "u8le");
        assert_eq!(name(0, 256), "u16le");
        assert_eq!(name(0, 65535), "u16le");
        assert_eq!(name(0, 65536), "u32le");
        assert_eq!(name(0, i64::from(u32::MAX)), "u32le");
        assert_eq!(name(-1, 127), "i8le");
        assert_eq!(name(-128, 0), "i8le");
        assert_eq!(name(-1, 128), "i16le");
        assert_eq!(name(-1024, 3071), "i16le");
        assert_eq!(name(i64::from(i32::MIN), 0), "i32le");
        assert_eq!(name(-1, i64::MAX), "i64le");
    }

    #[test]
    fn the_header_gives_the_version_the_shape_and_the_encoding() {
        let encoding = Encoding { bytes: 2, signed: false };
        assert_eq!(
            header(&GRAY_2X2, encoding),
            "dcmproof-pixel-fingerprint-v1\nrows=2\ncolumns=2\nframes=1\nsamples_per_pixel=1\n\
             photometric_interpretation=11:MONOCHROME2\nvalues=u16le\n\n"
        );
    }

    #[test]
    fn the_fingerprint_is_stable() {
        // The value comes from running the code: a change here changes every fingerprint already kept in a report.
        let data = u16_buffer(&[0, 1000, 2000, 4095]);
        assert_eq!(
            fingerprint(&GRAY_2X2, &data, U16, 4),
            "v1:sha256:823e447a5a84f8869ef2003f50f40c1b75744dc8075ee215a8e118379f734d13"
        );
    }

    #[test]
    fn the_same_values_have_the_same_fingerprint_whatever_bits_allocated() {
        let eight = vec![0u8, 10, 20, 255];
        let sixteen = u16_buffer(&[0, 10, 20, 255]);
        assert_eq!(fingerprint(&GRAY_2X2, &eight, U8, 4), fingerprint(&GRAY_2X2, &sixteen, U16, 4));
    }

    #[test]
    fn the_same_values_have_the_same_fingerprint_whatever_pixel_representation() {
        let data = u16_buffer(&[0, 10, 20, 4095]);
        assert_eq!(fingerprint(&GRAY_2X2, &data, U16, 4), fingerprint(&GRAY_2X2, &data, I16, 4));
    }

    #[test]
    fn the_same_bytes_read_with_another_sign_have_another_fingerprint() {
        // 0xFFFF is -1 when signed and 65535 when not: the values differ, so must the fingerprints.
        let data = u16_buffer(&[0xFFFF, 0x8000, 1, 2]);
        assert_ne!(fingerprint(&GRAY_2X2, &data, U16, 4), fingerprint(&GRAY_2X2, &data, I16, 4));
    }

    #[test]
    fn an_image_shown_as_a_negative_has_another_fingerprint() {
        // DICOM PS3.3, section C.7.6.3.1.2: the minimum value is displayed as black in MONOCHROME2, as white in
        // MONOCHROME1.
        let data = u16_buffer(&[0, 1000, 2000, 4095]);
        let negative = Shape { photometric_interpretation: "MONOCHROME1", ..GRAY_2X2 };
        assert_ne!(fingerprint(&GRAY_2X2, &data, U16, 4), fingerprint(&negative, &data, U16, 4));
    }

    #[test]
    fn the_same_values_in_another_shape_have_another_fingerprint() {
        let data = u16_buffer(&[0, 1000, 2000, 4095]);
        let one_row = Shape { rows: 1, columns: 4, ..GRAY_2X2 };
        assert_ne!(fingerprint(&GRAY_2X2, &data, U16, 4), fingerprint(&one_row, &data, U16, 4));
    }

    #[test]
    fn values_are_encoded_in_chunks_like_in_one_piece() {
        // More values than a chunk, written in a narrower type than they are stored in.
        let total = CHUNK + 3;
        let values: Vec<u16> = (0..total).map(|index| (index % 200) as u16).collect();
        let shape = Shape { rows: 1, columns: total as u32, ..GRAY_2X2 };
        let narrow: Vec<u8> = values.iter().map(|&value| value as u8).collect();
        assert_eq!(fingerprint(&shape, &u16_buffer(&values), U16, total), fingerprint(&shape, &narrow, U8, total));
    }

    #[test]
    fn hex_is_lowercase_and_zero_padded() {
        assert_eq!(hex(&[0x00, 0x0f, 0xab]), "000fab");
    }
}
