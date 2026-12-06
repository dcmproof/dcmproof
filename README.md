# dcmproof

[![CI](https://github.com/dcmproof/dcmproof/actions/workflows/ci.yml/badge.svg)](https://github.com/dcmproof/dcmproof/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/dcmproof)](https://crates.io/crates/dcmproof)
[![docs.rs](https://img.shields.io/docsrs/dcmproof)](https://docs.rs/dcmproof)
[![Coverage: 96 %](https://img.shields.io/badge/coverage-96%25-brightgreen)](https://github.com/dcmproof/dcmproof/blob/main/.github/workflows/ci.yml)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success)](https://github.com/dcmproof/dcmproof/blob/main/Cargo.toml)
[![License: MIT](https://img.shields.io/github/license/dcmproof/dcmproof)](https://github.com/dcmproof/dcmproof/blob/main/LICENSE)

Checks what a DICOM conversion did to the pixels: proves that a conversion is lossless, measures the loss of a lossy one, and catches a loss that the converted file does not declare.

Migrating an archive, recompressing it or moving it to the cloud changes the encoding of millions of medical images. A conversion presented as lossless that is not can go unnoticed for years. dcmproof decodes the original and the converted file, compares their pixel values one by one, and reports a verdict, the size of any difference, and a fingerprint of the pixels that lets the proof be checked again later, without the original.

> **dcmproof is a verification tool, not a medical device.** It must not be used for diagnosis. It is provided under the MIT License, without warranty.

**Status: early development (0.1).** The verdicts and the report format may still change before 1.0; every change is called out in the release notes.

- **Every value is compared.** Every sample of every frame, as an integer at the full width of Bits Allocated, including the bits above Bits Stored that a converter may drop.
- **Independent of the encoding.** Values are compared once decoded: a big-endian file and its little-endian copy hold different bytes and identical values.
- **Declared or not.** A loss is declared when the converted file says so, with Lossy Image Compression (0028,2110) "01" or a transfer syntax that is always lossy, such as JPEG Baseline. A loss that the file does not declare is the alarm dcmproof is made for.
- **A fingerprint for later.** The fingerprint covers the values, the shape and the photometric interpretation: two images have the same fingerprint if and only if the comparison finds them identical.
- **Made for files from elsewhere.** No `unsafe` code. A file whose attributes cannot describe an image returns an error, never a verdict.

## Install

```bash
cargo install dcmproof-cli
```

This installs the `dcmproof` command. The `dcmproof` crate is the library it is built on.

## Command line

A lossless conversion, to RLE:

```console
$ dcmproof compare MR_small.dcm MR_small_RLE.dcm
 original  MR_small.dcm
           Explicit VR Little Endian, 64 x 64, 1 frame, 1 MONOCHROME2, 16 bits allocated, 16 stored, signed
           pixel fingerprint v1:sha256:2621beb46a3a36eef4ac2eacf9c6d60876555184824846c10bcace117b02abca
converted  MR_small_RLE.dcm
           RLE Lossless, 64 x 64, 1 frame, 1 MONOCHROME2, 16 bits allocated, 16 stored, signed
           pixel fingerprint v1:sha256:2621beb46a3a36eef4ac2eacf9c6d60876555184824846c10bcace117b02abca
  verdict  IDENTICAL: 4096 samples compared, all equal
```

A lossy conversion to JPEG Baseline, declared by the converted file:

```console
$ dcmproof compare SC_rgb.dcm SC_rgb_jpeg_dcmtk.dcm
 original  SC_rgb.dcm
           Explicit VR Little Endian, 100 x 100, 1 frame, 3 RGB, 8 bits allocated, 8 stored, unsigned
           pixel fingerprint v1:sha256:de413c889e398c0d4a9f6b985cec44bc3021a0f82a11d8c01b59d5fd012ca5a8
converted  SC_rgb_jpeg_dcmtk.dcm
           JPEG Baseline (Process 1), 100 x 100, 1 frame, 3 RGB, 8 bits allocated, 8 stored, unsigned, Lossy Image Compression 01
           pixel fingerprint v1:sha256:3324967285da4e22d5f9d22321e9898e3d3722b1e44243745728a083bdb9fa61
  verdict  DECLARED LOSS: 10300 of 30000 samples differ, max |difference| 6, mean |difference| 0.5633, PSNR 46.74 dB; first at frame 0, row 0, column 0, sample 0: 255 -> 254
```

The same pair the other way round: an uncompressed file whose values differ from those of its source, and which no longer says that the image was lossy compressed. This is an undeclared loss, the case dcmproof is made to catch:

```console
$ dcmproof compare SC_rgb_jpeg_dcmtk.dcm SC_rgb.dcm
 original  SC_rgb_jpeg_dcmtk.dcm
           JPEG Baseline (Process 1), 100 x 100, 1 frame, 3 RGB, 8 bits allocated, 8 stored, unsigned, Lossy Image Compression 01
           pixel fingerprint v1:sha256:3324967285da4e22d5f9d22321e9898e3d3722b1e44243745728a083bdb9fa61
converted  SC_rgb.dcm
           Explicit VR Little Endian, 100 x 100, 1 frame, 3 RGB, 8 bits allocated, 8 stored, unsigned
           pixel fingerprint v1:sha256:de413c889e398c0d4a9f6b985cec44bc3021a0f82a11d8c01b59d5fd012ca5a8
  verdict  UNDECLARED LOSS: 10300 of 30000 samples differ, max |difference| 6, mean |difference| 0.5633, PSNR 46.74 dB; first at frame 0, row 0, column 0, sample 0: 254 -> 255
  warning  the original declares a lossy compression (Lossy Image Compression 01), the converted file no longer does (attribute absent)
```

The example files come from the [pydicom test set](https://github.com/pydicom/pydicom-data). `dcmproof compare --json` prints the full report, with every field described in the [API documentation](https://docs.rs/dcmproof/latest/dcmproof/struct.Report.html).

## Verdicts and exit codes

| Exit code | Verdict | Meaning |
|---|---|---|
| 0 | `identical` | Every value is the same in both files |
| 3 | `declared_loss` | The values differ, and the converted file declares a lossy compression |
| 4 | `undeclared_loss` | The values differ, and the converted file presents itself as lossless, or says nothing while its encoding can be lossless |
| 5 | `incomparable` | The two files do not hold the same image: rows, columns, frames, samples per pixel or photometric interpretation differ |
| 1 | | Error: a file could not be read or decoded, or its attributes cannot describe an image |
| 2 | | Invalid command line |

Besides the verdict, the report lists findings, printed as warnings:

| Finding | Meaning |
|---|---|
| `lossy_flag_reset` | The original declares a lossy compression and the converted file no longer does |
| `lossy_flag_missing` | The image went through a transfer syntax that is always lossy, but the converted file does not declare it |
| `original_exceeds_bits_stored` | Values of the original need more bits than its Bits Stored announces: a converter that trusts Bits Stored loses them |
| `converted_exceeds_bits_stored` | The same, for the converted file |

What dcmproof does not decide is whether a declared loss is acceptable: that is a medical and organizational decision.

## Library

```toml
[dependencies]
dcmproof = "0.1"
```

```rust,no_run
use dcmproof::{Verdict, compare_files};

fn main() -> Result<(), dcmproof::Error> {
    let report = compare_files("original.dcm", "converted.dcm")?;
    match &report.verdict {
        Verdict::Identical { samples } => println!("lossless: {samples} values compared, all equal"),
        Verdict::DeclaredLoss { difference } => println!("declared loss, PSNR {:.2} dB", difference.psnr_db),
        Verdict::UndeclaredLoss { difference } => println!("UNDECLARED LOSS: {} values differ", difference.differing_samples),
        Verdict::Incomparable { reason } => println!("incomparable: {reason}"),
    }
    println!("keep this fingerprint: {}", report.converted.pixel_fingerprint);
    Ok(())
}
```

`Report` implements `serde::Serialize`: the JSON of the command line is `serde_json::to_string_pretty(&report)`.

## What is supported

Pixel data is decoded by [dicom-rs](https://github.com/Enet4/dicom-rs).

| Transfer syntax | 0.1 |
|---|---|
| Implicit VR Little Endian, Explicit VR Little Endian, Explicit VR Big Endian, Deflated Explicit VR Little Endian | Yes |
| RLE Lossless | Yes, 8 and 16 bits allocated |
| JPEG Lossless (Process 14, and Selection Value 1) | Yes |
| JPEG Baseline (Process 1) | Yes |
| JPEG Extended (Process 2 & 4) | Partly: 12-bit images (Process 4) are not decoded yet |
| JPEG 2000, HTJ2K | Not yet: planned for the next version, see [why](https://github.com/dcmproof/dcmproof/blob/main/docs/architecture.md#decoders) |
| JPEG-LS, JPEG XL | Not yet |

Samples of 8, 16 and 32 bits are compared; 1-bit images and float pixel data are not yet.

Known limitation: dicom-rs 0.10 refuses some JPEG images larger than 16 MiB once decoded, when their frame is split into many fragments, such as the mammography MG1 of the DICOM WG04 test set. The error reads "Could not allocate frame".

## How it works

[docs/architecture.md](https://github.com/dcmproof/dcmproof/blob/main/docs/architecture.md) describes what is compared, the rules of each verdict and finding with the sections of the DICOM standard they follow, and the exact format of the fingerprint, so that another tool can compute it.

## Contributing and security

See [CONTRIBUTING.md](https://github.com/dcmproof/dcmproof/blob/main/CONTRIBUTING.md). Report vulnerabilities privately, as described in [SECURITY.md](https://github.com/dcmproof/dcmproof/blob/main/SECURITY.md). **Never attach a file holding real patient data**, in an issue or anywhere else.

## License

[MIT](https://github.com/dcmproof/dcmproof/blob/main/LICENSE)
