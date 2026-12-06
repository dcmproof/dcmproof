//! Sample values and the value-by-value comparison of two decoded images.
//!
//! Samples are compared as integers at the full width of Bits Allocated, sign-extended when Pixel Representation is
//! signed. They are not masked to Bits Stored: bits above Bits Stored that a converter drops are a loss, and must be
//! seen as one (see [`count_exceeding_bits_stored`]).

use serde::Serialize;

/// How the samples of a decoded image are laid out in its buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SampleLayout {
    /// Bytes per sample: 1, 2 or 4 (Bits Allocated / 8).
    pub bytes: usize,
    /// Bits Stored (0028,0101).
    pub bits_stored: u16,
    /// Pixel Representation (0028,0103) is 1: samples are two's complement integers.
    pub signed: bool,
}

impl SampleLayout {
    /// The value of the sample at `index` in a little-endian buffer, at the full width of the sample.
    pub fn value(&self, data: &[u8], index: usize) -> i64 {
        let start = index * self.bytes;
        let bytes = &data[start..start + self.bytes];
        match (self.bytes, self.signed) {
            (1, false) => i64::from(bytes[0]),
            (1, true) => i64::from(bytes[0] as i8),
            (2, false) => i64::from(u16::from_le_bytes([bytes[0], bytes[1]])),
            (2, true) => i64::from(i16::from_le_bytes([bytes[0], bytes[1]])),
            (4, false) => i64::from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
            (4, true) => i64::from(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
            _ => unreachable!("sample sizes other than 1, 2 and 4 bytes are rejected when the image is loaded"),
        }
    }

    /// Whether a value needs more bits than Bits Stored announces (DICOM PS3.5, section 8.1.1).
    ///
    /// Bits Stored is at least 1: images with Bits Stored 0 are refused when they are loaded.
    pub fn exceeds_bits_stored(&self, value: i64) -> bool {
        let stored = u32::from(self.bits_stored);
        if stored >= 63 || stored as usize >= self.bytes * 8 {
            return false;
        }
        if self.signed {
            let limit = 1i64 << (stored - 1);
            value < -limit || value >= limit
        } else {
            value < 0 || value >= 1i64 << stored
        }
    }

    /// The largest value Bits Stored can hold, used as the peak of the PSNR.
    fn peak(&self) -> f64 {
        let stored = i32::from(self.bits_stored.min(62));
        if self.signed { 2f64.powi(stored - 1) - 1.0 } else { 2f64.powi(stored) - 1.0 }
    }
}

/// The shape shared by two images that are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub rows: u32,
    pub columns: u32,
    pub samples_per_pixel: u16,
}

impl Geometry {
    fn locate(&self, index: usize) -> (u32, u32, u32, u16) {
        let samples_per_pixel = usize::from(self.samples_per_pixel);
        let samples_per_frame = self.rows as usize * self.columns as usize * samples_per_pixel;
        let frame = index / samples_per_frame;
        let in_frame = index % samples_per_frame;
        let pixel = in_frame / samples_per_pixel;
        let sample = in_frame % samples_per_pixel;
        let columns = self.columns as usize;
        // The casts cannot truncate: each part is bounded by a u32 or u16 attribute of the image.
        (frame as u32, (pixel / columns) as u32, (pixel % columns) as u32, sample as u16)
    }
}

/// Where a sample sits in the image, and its two values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SampleLocation {
    /// Frame number, from 0.
    pub frame: u32,
    /// Row, from 0 at the top.
    pub row: u32,
    /// Column, from 0 at the left.
    pub column: u32,
    /// Sample within the pixel, from 0 (for RGB: 0 is red).
    pub sample: u16,
    /// Value in the original file.
    pub original: i64,
    /// Value in the converted file.
    pub converted: i64,
}

/// How the samples of the converted file differ from those of the original.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Difference {
    /// Number of samples whose values differ.
    pub differing_samples: u64,
    /// Number of samples compared.
    pub total_samples: u64,
    /// Largest absolute difference between two values.
    pub max_abs_difference: u64,
    /// Mean absolute difference over all samples compared.
    pub mean_abs_difference: f64,
    /// Peak signal-to-noise ratio in decibels, the peak being the largest value Bits Stored of the original can hold.
    pub psnr_db: f64,
    /// The first differing sample, in the order frame, row, column, sample.
    pub first: SampleLocation,
}

/// Compares two images sample by sample. Returns `None` when every value is equal.
///
/// Both buffers are little-endian, interleaved (frame, row, column, sample), and hold `total` samples.
pub(crate) fn compare(
    original: (&[u8], SampleLayout),
    converted: (&[u8], SampleLayout),
    geometry: Geometry,
    total: usize,
) -> Option<Difference> {
    let (original_data, original_layout) = original;
    let (converted_data, converted_layout) = converted;
    let mut differing = 0u64;
    let mut max_abs = 0u64;
    let mut sum_abs = 0u128;
    let mut sum_squares = 0u128;
    let mut first = None;
    for index in 0..total {
        let a = original_layout.value(original_data, index);
        let b = converted_layout.value(converted_data, index);
        if a == b {
            continue;
        }
        let abs = a.abs_diff(b);
        differing += 1;
        max_abs = max_abs.max(abs);
        sum_abs += u128::from(abs);
        sum_squares += u128::from(abs) * u128::from(abs);
        if first.is_none() {
            let (frame, row, column, sample) = geometry.locate(index);
            first = Some(SampleLocation { frame, row, column, sample, original: a, converted: b });
        }
    }
    let first = first?;
    let count = total as f64;
    let mse = sum_squares as f64 / count;
    let peak = original_layout.peak();
    Some(Difference {
        differing_samples: differing,
        total_samples: total as u64,
        max_abs_difference: max_abs,
        mean_abs_difference: sum_abs as f64 / count,
        psnr_db: 10.0 * (peak * peak / mse).log10(),
        first,
    })
}

/// Counts the samples whose value needs more bits than Bits Stored announces.
///
/// Such values (often a padding value written over 16 bits in a 12-bit image) are the first to be lost by a
/// converter that trusts Bits Stored.
pub(crate) fn count_exceeding_bits_stored(data: &[u8], layout: SampleLayout, total: usize) -> u64 {
    (0..total).filter(|&index| layout.exceeds_bits_stored(layout.value(data, index))).count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    const U16_12_BITS: SampleLayout = SampleLayout { bytes: 2, bits_stored: 12, signed: false };
    const I16_16_BITS: SampleLayout = SampleLayout { bytes: 2, bits_stored: 16, signed: true };
    const GRAY_2X2: Geometry = Geometry { rows: 2, columns: 2, samples_per_pixel: 1 };

    fn u16_buffer(values: &[u16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn i16_buffer(values: &[i16]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    #[test]
    fn equal_buffers_have_no_difference() {
        let data = u16_buffer(&[0, 1, 2, 4095]);
        assert_eq!(compare((&data, U16_12_BITS), (&data, U16_12_BITS), GRAY_2X2, 4), None);
    }

    #[test]
    fn a_difference_reports_its_count_size_and_first_location() {
        let original = u16_buffer(&[10, 20, 30, 40]);
        let converted = u16_buffer(&[10, 21, 30, 37]);
        let difference = compare((&original, U16_12_BITS), (&converted, U16_12_BITS), GRAY_2X2, 4).unwrap();
        assert_eq!(difference.differing_samples, 2);
        assert_eq!(difference.total_samples, 4);
        assert_eq!(difference.max_abs_difference, 3);
        assert_eq!(difference.mean_abs_difference, 1.0);
        assert_eq!(
            difference.first,
            SampleLocation { frame: 0, row: 0, column: 1, sample: 0, original: 20, converted: 21 }
        );
    }

    #[test]
    fn signed_samples_are_compared_as_negative_values() {
        let original = i16_buffer(&[-1024, -2000, 0, 3071]);
        let converted = i16_buffer(&[-1024, -1999, 0, 3071]);
        let difference = compare((&original, I16_16_BITS), (&converted, I16_16_BITS), GRAY_2X2, 4).unwrap();
        assert_eq!(difference.first.original, -2000);
        assert_eq!(difference.first.converted, -1999);
        assert_eq!(difference.max_abs_difference, 1);
    }

    #[test]
    fn bits_above_bits_stored_are_compared() {
        // DICOM PS3.5, section 8.1.1: 0xF830 does not fit in 12 unsigned bits. A converter that keeps only 12 bits
        // writes 0x0830: the values differ, and the loss must be reported.
        let original = u16_buffer(&[0xF830, 0, 0, 0]);
        let converted = u16_buffer(&[0x0830, 0, 0, 0]);
        let difference = compare((&original, U16_12_BITS), (&converted, U16_12_BITS), GRAY_2X2, 4).unwrap();
        assert_eq!(difference.max_abs_difference, 0xF000);
        assert_eq!(count_exceeding_bits_stored(&original, U16_12_BITS, 4), 1);
        assert_eq!(count_exceeding_bits_stored(&converted, U16_12_BITS, 4), 0);
    }

    #[test]
    fn signed_bits_stored_range_is_symmetric_around_zero() {
        let signed_12 = SampleLayout { bytes: 2, bits_stored: 12, signed: true };
        assert!(!signed_12.exceeds_bits_stored(-2048));
        assert!(!signed_12.exceeds_bits_stored(2047));
        assert!(signed_12.exceeds_bits_stored(-2049));
        assert!(signed_12.exceeds_bits_stored(2048));
    }

    #[test]
    fn values_compare_across_different_sample_sizes() {
        // An 8-bit original converted to a 16-bit allocation keeps the same values.
        let original = vec![1u8, 2, 3, 255];
        let converted = u16_buffer(&[1, 2, 3, 255]);
        let eight = SampleLayout { bytes: 1, bits_stored: 8, signed: false };
        let sixteen = SampleLayout { bytes: 2, bits_stored: 8, signed: false };
        assert_eq!(compare((&original, eight), (&converted, sixteen), GRAY_2X2, 4), None);
    }

    #[test]
    fn the_first_difference_is_located_in_frame_row_column_and_sample() {
        // Two frames of 2 x 2 RGB pixels: index 20 is frame 1, pixel 2 (row 1, column 0), sample 2 (blue).
        let rgb = Geometry { rows: 2, columns: 2, samples_per_pixel: 3 };
        assert_eq!(rgb.locate(20), (1, 1, 0, 2));
    }

    #[test]
    fn psnr_uses_the_peak_of_bits_stored() {
        // One sample off by 1 out of 4, 12 unsigned bits: MSE 0.25, peak 4095.
        let original = u16_buffer(&[0, 0, 0, 0]);
        let converted = u16_buffer(&[1, 0, 0, 0]);
        let difference = compare((&original, U16_12_BITS), (&converted, U16_12_BITS), GRAY_2X2, 4).unwrap();
        let expected = 10.0 * (4095.0f64 * 4095.0 / 0.25).log10();
        assert!((difference.psnr_db - expected).abs() < 1e-9);
    }
}
