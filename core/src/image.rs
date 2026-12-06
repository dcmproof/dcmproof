//! Reading a DICOM file and decoding its pixel data into a buffer that can be compared and fingerprinted.

use std::borrow::Cow;
use std::path::Path;

use crate::declaration;
use crate::error::Error;
use crate::fingerprint::{self, Shape};
use crate::pixels::{Geometry, SampleLayout};
use dicom_dictionary_std::tags;
use dicom_pixeldata::{PixelDecoder, PixelRepresentation, PlanarConfiguration};
use serde::Serialize;

/// What dcmproof read from one file: its identity, how its pixels are described, what it declares about lossy
/// compression, and the fingerprint of its decoded pixels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageSummary {
    /// The path given to dcmproof.
    pub path: String,
    /// Media Storage SOP Instance UID (0002,0003).
    pub sop_instance_uid: String,
    /// Transfer Syntax UID (0002,0010).
    pub transfer_syntax_uid: String,
    /// Name of the transfer syntax, when dcmproof knows it.
    pub transfer_syntax_name: Option<&'static str>,
    /// Rows (0028,0010).
    pub rows: u32,
    /// Columns (0028,0011).
    pub columns: u32,
    /// Number of frames (0028,0008), 1 when absent.
    pub frames: u32,
    /// Samples per Pixel (0028,0002).
    pub samples_per_pixel: u16,
    /// Bits Allocated (0028,0100).
    pub bits_allocated: u16,
    /// Bits Stored (0028,0101).
    pub bits_stored: u16,
    /// Pixel Representation (0028,0103) is 1.
    pub signed: bool,
    /// Photometric Interpretation (0028,0004) of the decoded pixels.
    pub photometric_interpretation: String,
    /// Lossy Image Compression (0028,2110), when present.
    pub lossy_image_compression: Option<String>,
    /// Fingerprint of the decoded pixels: `v1:sha256:` followed by 64 hexadecimal digits.
    ///
    /// It is the SHA-256 of what the comparison looks at: the shape of the image, its photometric interpretation and
    /// its values. Two images have the same fingerprint if and only if the comparison finds them identical, whatever
    /// their transfer syntax, Bits Allocated or Pixel Representation. Kept in a report, it lets a file be checked
    /// again later without the original. The format is described in `docs/architecture.md`.
    pub pixel_fingerprint: String,
}

/// A file whose pixel data is decoded, interleaved and little-endian.
pub(crate) struct DecodedImage {
    pub summary: ImageSummary,
    pub samples: Vec<u8>,
    pub layout: SampleLayout,
    pub total_samples: usize,
}

impl DecodedImage {
    pub fn geometry(&self) -> Geometry {
        Geometry {
            rows: self.summary.rows,
            columns: self.summary.columns,
            samples_per_pixel: self.summary.samples_per_pixel,
        }
    }
}

/// Reads a DICOM file and decodes its pixel data.
pub(crate) fn load(path: &Path) -> Result<DecodedImage, Error> {
    let object =
        dicom_object::open_file(path).map_err(|source| Error::Read { path: path.into(), source: source.into() })?;
    let decoded =
        object.decode_pixel_data().map_err(|source| Error::Decode { path: path.into(), source: source.into() })?;

    let bits_allocated = decoded.bits_allocated();
    if !matches!(bits_allocated, 8 | 16 | 32) {
        return Err(Error::UnsupportedBitsAllocated { path: path.into(), bits_allocated });
    }
    // DICOM PS3.5, section 8.1.1: "Bits Stored (0028,0101) shall never be larger than Bits Allocated (0028,0100)".
    // Bits Stored 0 leaves no bit for the values.
    let bits_stored = decoded.bits_stored();
    if bits_stored == 0 || bits_stored > bits_allocated {
        return Err(Error::InvalidAttributes {
            path: path.into(),
            reason: format!("Bits Stored {bits_stored} is not between 1 and Bits Allocated {bits_allocated}"),
        });
    }
    let layout = SampleLayout {
        bytes: usize::from(bits_allocated / 8),
        bits_stored,
        signed: decoded.pixel_representation() == PixelRepresentation::Signed,
    };
    let rows = decoded.rows();
    let columns = decoded.columns();
    let frames = decoded.number_of_frames();
    let samples_per_pixel = decoded.samples_per_pixel();
    let shape = format!("{rows} rows x {columns} columns x {frames} frames x {samples_per_pixel} samples per pixel");
    // The attributes come from the file: their product can overflow, and wrapping around to a small number would
    // compare a few samples, or none, and call the images identical.
    let (total_samples, total_bytes) = [columns as usize, frames as usize, usize::from(samples_per_pixel)]
        .into_iter()
        .try_fold(rows as usize, usize::checked_mul)
        .and_then(|samples| Some((samples, samples.checked_mul(layout.bytes)?)))
        .ok_or_else(|| Error::InvalidAttributes { path: path.into(), reason: format!("{shape} is too large") })?;
    // Comparing no sample proves nothing.
    if total_samples == 0 {
        return Err(Error::InvalidAttributes {
            path: path.into(),
            reason: format!("{shape}: the image holds no sample"),
        });
    }

    let data = decoded.data();
    if data.len() < total_bytes {
        return Err(Error::InvalidPixelData {
            path: path.into(),
            reason: format!("{} bytes decoded, {total_bytes} expected for {shape}", data.len()),
        });
    }
    let data = &data[..total_bytes];
    let interleaved = match decoded.planar_configuration() {
        PlanarConfiguration::PixelFirst if samples_per_pixel > 1 => {
            Cow::Owned(interleave(data, rows as usize * columns as usize, usize::from(samples_per_pixel), layout.bytes))
        }
        _ => Cow::Borrowed(data),
    };
    let samples = to_little_endian(interleaved, layout.bytes);

    let lossy_image_compression = object
        .element_opt(tags::LOSSY_IMAGE_COMPRESSION)
        .ok()
        .flatten()
        .and_then(|element| element.to_str().ok())
        .map(|value| value.trim().to_owned());
    let transfer_syntax_uid = object.meta().transfer_syntax().to_owned();

    let photometric_interpretation = decoded.photometric_interpretation().to_string();
    let pixel_fingerprint = fingerprint::fingerprint(
        &Shape { rows, columns, frames, samples_per_pixel, photometric_interpretation: &photometric_interpretation },
        &samples,
        layout,
        total_samples,
    );
    let summary = ImageSummary {
        path: path.display().to_string(),
        sop_instance_uid: object.meta().media_storage_sop_instance_uid().to_owned(),
        transfer_syntax_name: declaration::transfer_syntax_name(&transfer_syntax_uid),
        transfer_syntax_uid,
        rows,
        columns,
        frames,
        samples_per_pixel,
        bits_allocated,
        bits_stored: layout.bits_stored,
        signed: layout.signed,
        photometric_interpretation,
        lossy_image_compression,
        pixel_fingerprint,
    };
    Ok(DecodedImage { summary, samples, layout, total_samples })
}

/// Turns color planes (all red, then all green, then all blue, for each frame) into interleaved pixels.
///
/// The frame size is not 0: `load` refuses an image that holds no sample, and its product of dimensions cannot
/// overflow.
fn interleave(data: &[u8], pixels_per_frame: usize, samples_per_pixel: usize, bytes: usize) -> Vec<u8> {
    let frame_size = pixels_per_frame * samples_per_pixel * bytes;
    let plane_size = pixels_per_frame * bytes;
    let mut out = Vec::with_capacity(data.len());
    for frame in data.chunks_exact(frame_size) {
        for pixel in 0..pixels_per_frame {
            for sample in 0..samples_per_pixel {
                let start = sample * plane_size + pixel * bytes;
                out.extend_from_slice(&frame[start..start + bytes]);
            }
        }
    }
    out
}

/// The decoder writes samples in the byte order of the machine; dcmproof compares and hashes them in little-endian.
fn to_little_endian(data: Cow<'_, [u8]>, bytes: usize) -> Vec<u8> {
    let mut data = data.into_owned();
    if cfg!(target_endian = "big") && bytes > 1 {
        for sample in data.chunks_exact_mut(bytes) {
            sample.reverse();
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_planes_are_interleaved_frame_by_frame() {
        // Two frames of two 8-bit RGB pixels, stored plane by plane (Planar Configuration 1).
        let planar = [1, 2, 10, 20, 100, 200, 3, 4, 30, 40, 101, 201];
        assert_eq!(interleave(&planar, 2, 3, 1), [1, 10, 100, 2, 20, 200, 3, 30, 101, 4, 40, 201]);
    }

    #[test]
    fn interleaving_keeps_multi_byte_samples_whole() {
        // One frame of two 16-bit RGB pixels.
        let planar = [1, 0, 2, 0, 10, 0, 20, 0, 100, 0, 200, 0];
        assert_eq!(interleave(&planar, 2, 3, 2), [1, 0, 10, 0, 100, 0, 2, 0, 20, 0, 200, 0]);
    }
}
