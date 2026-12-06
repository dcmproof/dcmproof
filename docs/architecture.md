# Architecture

How dcmproof compares two files, what its verdicts mean, and why the code is organized as it is.

## What is compared

dcmproof answers one question: **what did the conversion do to the pixels, and does the converted file declare it?** A lossless conversion is the case where the answer is "nothing".

1. Both files are read with [dicom-object](https://crates.io/crates/dicom-object) and their pixel data decoded with [dicom-pixeldata](https://crates.io/crates/dicom-pixeldata), without any LUT, rescale or color transformation.
2. A file whose attributes cannot describe an image is refused with an error, never compared: an image that holds no sample (Rows, Columns or Number of Frames is 0), dimensions whose product is too large to address, or Bits Stored outside 1 to Bits Allocated (DICOM PS3.5, section 8.1.1). Comparing no sample would prove nothing.
3. The decoded samples are put in one order, frame, row, column, sample (color planes interleaved when Planar Configuration is 1), little-endian.
4. If the two images do not have the same rows, columns, frames, samples per pixel and photometric interpretation, the verdict is **incomparable**.
5. Otherwise the samples are compared one to one, as integers at the full width of Bits Allocated, sign-extended when Pixel Representation is 1. They are **not masked to Bits Stored**: bits above Bits Stored that a converter drops are a loss, and must be seen as one (DICOM PS3.5, section 8.1.1).

Comparing decoded values, rather than bytes, is what makes the comparison independent of the transfer syntax: a big-endian file and its little-endian copy hold different bytes and identical values.

## Verdicts

| Verdict | Rule | Exit code |
|---|---|---|
| `identical` | Every sample has the same value | 0 |
| `declared_loss` | Values differ; the converted file has Lossy Image Compression (0028,2110) = "01" (DICOM PS3.3, section C.7.6.1.1.5) and a transfer syntax that is not lossless-only (DICOM PS3.5, section 10) | 3 |
| `undeclared_loss` | Values differ, and the converted file does not declare it | 4 |
| `incomparable` | The two images do not have the same shape | 5 |

A difference comes with its size: number of differing samples, largest and mean absolute difference, PSNR (the peak being the largest value Bits Stored of the original can hold) and the first differing sample.

**What dcmproof does not decide**: whether a declared loss is acceptable. That is a medical and organizational decision. Policies with thresholds per modality are planned.

## Findings

Problems reported besides the verdict:

| Finding | Meaning |
|---|---|
| `lossy_flag_reset` | The original has Lossy Image Compression "01" and the converted file does not. Once set to "01", the value must not be reset (DICOM PS3.3, section C.7.6.1.1.5) |
| `original_exceeds_bits_stored` | Samples of the original need more bits than its Bits Stored announces. A converter that trusts Bits Stored loses them |
| `converted_exceeds_bits_stored` | The same, for the converted file |

## Fingerprint

`pixel_sha256` is the SHA-256 of the decoded samples, in the order frame, row, column, sample, each written as a little-endian integer of Bits Allocated / 8 bytes, exactly as decoded. Two files with identical values and the same Bits Allocated have the same fingerprint, whatever their transfer syntax. Kept in a report, it lets the converted file be checked again later, without the original.

## Decoders

Pixel data is decoded by dicom-rs, with its default decoders: native encodings, deflate, RLE (8 and 16 bits), JPEG (lossless, baseline, extended, through [jpeg-decoder](https://crates.io/crates/jpeg-decoder)).

JPEG 2000 and HTJ2K are **not enabled** in 0.1. dicom-rs decodes them through OpenJPEG, either the C library (`openjpeg-sys`) or its Rust port (`openjp2`). With `openjp2` 0.6.1, decoding a JPEG 2000 file from the test set frees a null pointer when a code block is released (`opj_tcd_code_block_dec_deallocate`, `tcd.rs`), which is undefined behavior; debug builds stop on it. dcmproof forbids `unsafe` code and is meant to read untrusted files: it does not ship a decoder with known undefined behavior. The options under study are a pure Rust decoder (such as the `htj2k` or `j2k` crates) and the OpenJPEG C library as an optional second decoder.

## Source layout

| Crate | Folder | Module | Holds |
|---|---|---|---|
| `dcmproof` | `core/` | `image` | Reading a file, decoding its pixel data, interleaving the color planes, the fingerprint, `ImageSummary` |
| | | `pixels` | Sample values at full width, the comparison, `Difference`, the Bits Stored check |
| | | `declaration` | Transfer syntaxes known by name, the lossless-only ones, Lossy Image Compression |
| | | `report` | `compare_files`, `Report`, `Verdict`, `Finding` |
| | | `error` | `Error` |
| `dcmproof-cli` | `cli/` | `main` | The `dcmproof` command: arguments, text and JSON output, exit codes |

## Test files

Tests use public test sets, downloaded on first use by [dicom-test-files](https://crates.io/crates/dicom-test-files), mainly the [pydicom test files](https://github.com/pydicom/pydicom-data) (MIT). Each pair is an original and a version of it in another transfer syntax. Other public sources: the HTJ2K conformance codestreams of ITU-T T.803 ([gitlab.com/wg1/htj2k-codestreams](https://gitlab.com/wg1/htj2k-codestreams)), [The Cancer Imaging Archive](https://www.cancerimagingarchive.net) and the NCI Imaging Data Commons for realistic volumes. Never real patient data.
