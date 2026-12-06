//! Synthetic DICOM files, written by the tests themselves, for the cases that no public test file covers.

use std::path::PathBuf;

use dicom_core::{DataElement, PrimitiveValue, Tag, VR};
use dicom_dictionary_std::tags;
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};

/// The attributes of a synthetic image in Explicit VR Little Endian.
#[derive(Clone)]
pub struct Image {
    pub rows: u16,
    pub columns: u16,
    pub frames: Option<&'static str>,
    pub samples_per_pixel: u16,
    pub planar_configuration: Option<u16>,
    pub photometric_interpretation: &'static str,
    pub bits_allocated: u16,
    pub bits_stored: u16,
    pub signed: bool,
    pub pixel_data: PrimitiveValue,
}

impl Image {
    /// A 2 x 2 monochrome image of 16-bit unsigned samples, 12 bits stored.
    pub fn gray(values: [u16; 4]) -> Self {
        Image {
            rows: 2,
            columns: 2,
            frames: None,
            samples_per_pixel: 1,
            planar_configuration: None,
            photometric_interpretation: "MONOCHROME2",
            bits_allocated: 16,
            bits_stored: 12,
            signed: false,
            pixel_data: PrimitiveValue::U16(values.into_iter().collect()),
        }
    }

    /// Writes the image to a file named `name` in the temporary folder of the tests, and returns its path.
    pub fn write(&self, name: &str) -> PathBuf {
        let sop_class = "1.2.840.10008.5.1.4.1.1.7"; // Secondary Capture Image Storage
        let sop_instance = "2.25.1";
        let mut object = InMemDicomObject::new_empty();
        let mut put = |tag: Tag, vr: VR, value: PrimitiveValue| object.put(DataElement::new(tag, vr, value));
        put(tags::SOP_CLASS_UID, VR::UI, sop_class.into());
        put(tags::SOP_INSTANCE_UID, VR::UI, sop_instance.into());
        put(tags::SAMPLES_PER_PIXEL, VR::US, self.samples_per_pixel.into());
        put(tags::PHOTOMETRIC_INTERPRETATION, VR::CS, self.photometric_interpretation.into());
        if let Some(planar_configuration) = self.planar_configuration {
            put(tags::PLANAR_CONFIGURATION, VR::US, planar_configuration.into());
        }
        if let Some(frames) = self.frames {
            put(tags::NUMBER_OF_FRAMES, VR::IS, frames.into());
        }
        put(tags::ROWS, VR::US, self.rows.into());
        put(tags::COLUMNS, VR::US, self.columns.into());
        put(tags::BITS_ALLOCATED, VR::US, self.bits_allocated.into());
        put(tags::BITS_STORED, VR::US, self.bits_stored.into());
        put(tags::HIGH_BIT, VR::US, self.bits_stored.saturating_sub(1).into());
        put(tags::PIXEL_REPRESENTATION, VR::US, u16::from(self.signed).into());
        let vr = if self.bits_allocated > 8 { VR::OW } else { VR::OB };
        put(tags::PIXEL_DATA, vr, self.pixel_data.clone());
        let meta = FileMetaTableBuilder::new()
            .transfer_syntax("1.2.840.10008.1.2.1") // Explicit VR Little Endian
            .media_storage_sop_class_uid(sop_class)
            .media_storage_sop_instance_uid(sop_instance);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        object.with_meta(meta).unwrap().write_to_file(&path).unwrap();
        path
    }
}
