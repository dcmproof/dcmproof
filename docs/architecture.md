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
| `declared_loss` | Values differ, and the converted file declares a lossy compression: its transfer syntax is not lossless-only, its Lossy Image Compression (0028,2110) is not "00", and either that attribute is "01" (DICOM PS3.3, section C.7.6.1.1.5) or the transfer syntax is always lossy | 3 |
| `undeclared_loss` | Values differ, and the converted file does not declare it: it presents itself as lossless, or says nothing while its transfer syntax can be lossless | 4 |
| `incomparable` | The two images do not have the same shape | 5 |

What a transfer syntax says about the loss of information decides between the two:

| Transfer syntax | Examples | A difference is declared when |
|---|---|---|
| Lossless-only (DICOM PS3.5, section 10) | Native encodings, RLE Lossless, JPEG Lossless, JPEG-LS Lossless, JPEG 2000 and HTJ2K "Lossless Only", JPEG XL Lossless | Never: the file presents itself as lossless |
| Always lossy, as its name in DICOM PS3.6, table A-1, says | JPEG Baseline (Process 1), JPEG Extended (Process 2 & 4), JPEG-LS Lossy (Near-Lossless) | Lossy Image Compression is "01" or absent; the absence is reported as `lossy_flag_missing` |
| Either, depending on how the data was encoded | JPEG 2000, HTJ2K, JPEG XL | Lossy Image Compression is "01" |

Lossy Image Compression "00" says that the image has not been subjected to lossy compression: a file that says so and whose values differ is an undeclared loss, whatever its transfer syntax.

A difference comes with its size: number of differing samples, largest and mean absolute difference, PSNR (the peak being the largest value Bits Stored of the original can hold) and the first differing sample.

**What dcmproof does not decide**: whether a declared loss is acceptable. That is a medical and organizational decision. Policies with thresholds per modality are planned.

## Findings

Problems reported besides the verdict:

| Finding | Meaning |
|---|---|
| `lossy_flag_reset` | The original has Lossy Image Compression "01" and the converted file does not. Once set to "01", the value must not be reset (DICOM PS3.3, section C.7.6.1.1.5) |
| `lossy_flag_missing` | The converted file uses a transfer syntax that is always lossy, or comes from an original that does, and its Lossy Image Compression is not "01". An image that has been lossy compressed keeps the mark when it is later stored losslessly (DICOM PS3.3, section C.7.6.1.1.5); without it, a lossy image recompressed losslessly looks as if it had never been degraded |
| `original_exceeds_bits_stored` | Samples of the original need more bits than its Bits Stored announces. A converter that trusts Bits Stored loses them |
| `converted_exceeds_bits_stored` | The same, for the converted file |

## Fingerprint

`pixel_fingerprint` summarizes exactly what the comparison looks at, so that a file can be checked again later, without the original: two images have the same fingerprint if and only if the comparison finds them identical, whatever their transfer syntax, Bits Allocated or Pixel Representation (barring a SHA-256 collision). It reads `v1:sha256:` followed by the 64 lowercase hexadecimal digits of a SHA-256. The version says how it was computed; a future format will get another version, and fingerprints kept in reports stay interpretable.

The hashed bytes are a header, then the values. The header is ASCII, one line per field, each line ending with a line feed, and an empty line at the end:

```text
dcmproof-pixel-fingerprint-v1
rows=512
columns=512
frames=1
samples_per_pixel=1
photometric_interpretation=11:MONOCHROME2
values=i16le

```

- `rows`, `columns`, `frames`, `samples_per_pixel`: the decoded image, in decimal; `frames` is 1 when Number of Frames is absent.
- `photometric_interpretation`: its length in bytes, a colon, then its value, so that the header cannot be read in two ways. MONOCHROME1 and MONOCHROME2 hold the same values and display them inverted (DICOM PS3.3, section C.7.6.3.1.2): they must not share a fingerprint.
- `values`: how each value is written, the smallest little-endian integer type that holds every value of the image. `u8le`, `u16le`, `u32le` or `u64le` when no value is negative; `i8le`, `i16le`, `i32le` or `i64le` otherwise.

The values follow, in the order frame, row, column, sample (color planes interleaved), as the comparison reads them: at the full width of Bits Allocated, sign-extended when Pixel Representation is 1. The type depends on the values only, so an 8-bit image and its 16-bit copy with the same values have the same fingerprint, while the same bytes read as signed and as unsigned do not. For the usual images (8-bit, 12 or 16-bit unsigned, 16-bit signed), the bytes hashed are the decoded samples themselves.

For example, a 2 x 2 MONOCHROME2 image holding 0, 1000, 2000 and 4095 is hashed as the header above with `rows=2`, `columns=2` and `values=u16le`, followed by the eight bytes `00 00 e8 03 d0 07 ff 0f`; its fingerprint is `v1:sha256:823e447a5a84f8869ef2003f50f40c1b75744dc8075ee215a8e118379f734d13`.

## Decoders

Pixel data is decoded by dicom-rs, with its default decoders: native encodings, deflate, RLE (8 and 16 bits), JPEG (lossless, baseline, extended, through [jpeg-decoder](https://crates.io/crates/jpeg-decoder)).

JPEG 2000 and HTJ2K are **not enabled** in 0.1. dicom-rs decodes them through OpenJPEG, either the C library (`openjpeg-sys`) or its Rust port (`openjp2`). With `openjp2` 0.6.1, decoding a JPEG 2000 file from the test set frees a null pointer when a code block is released (`opj_tcd_code_block_dec_deallocate`, `tcd.rs`), which is undefined behavior; debug builds stop on it. dcmproof forbids `unsafe` code and is meant to read untrusted files: it does not ship a decoder with known undefined behavior. The options under study are a pure Rust decoder (such as the `htj2k` or `j2k` crates) and the OpenJPEG C library as an optional second decoder.

## Source layout

| Crate | Folder | Module | Holds |
|---|---|---|---|
| `dcmproof` | `core/` | `image` | Reading a file, decoding its pixel data, interleaving the color planes, `ImageSummary` |
| | | `pixels` | Sample values at full width, the comparison, `Difference`, the Bits Stored check |
| | | `declaration` | Transfer syntaxes known by name, the lossless-only ones, Lossy Image Compression |
| | | `fingerprint` | The pixel fingerprint and its format |
| | | `report` | `compare_files`, `Report`, `Verdict`, `Finding` |
| | | `error` | `Error` |
| `dcmproof-cli` | `cli/` | `main` | The `dcmproof` command: arguments, text and JSON output, exit codes |

## Test files

Tests use public test sets, downloaded on first use by [dicom-test-files](https://crates.io/crates/dicom-test-files), mainly the [pydicom test files](https://github.com/pydicom/pydicom-data) (MIT). Each pair is an original and a version of it in another transfer syntax. Other public sources: the HTJ2K conformance codestreams of ITU-T T.803 ([gitlab.com/wg1/htj2k-codestreams](https://gitlab.com/wg1/htj2k-codestreams)), [The Cancer Imaging Archive](https://www.cancerimagingarchive.net) and the NCI Imaging Data Commons for realistic volumes. Never real patient data.
