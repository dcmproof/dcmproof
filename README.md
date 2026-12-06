# dcmproof

Checks what a DICOM conversion did to the pixels: proves that a conversion is lossless, measures the loss of a lossy one, and catches a loss that the converted file does not declare.

Migrating an archive, recompressing it or moving it to the cloud changes the transfer syntax of millions of files. dcmproof decodes the original and the converted file, compares their samples value by value, and reports a verdict and a fingerprint of the decoded pixels, which lets the proof be checked again later without the original.

> **dcmproof is a verification tool, not a medical device.** It must not be used for diagnosis. It is provided under the MIT License, without warranty.

**Status: early development (0.1).** The verdicts and the report format may still change. See [docs/architecture.md](docs/architecture.md) for what is compared and how.

## Command line

```bash
cargo install dcmproof-cli
```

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

The example files come from the [pydicom test set](https://github.com/pydicom/pydicom-data). `--json` prints the full report.

| Exit code | Meaning |
|---|---|
| 0 | Identical pixels |
| 1 | Error: a file could not be read or decoded |
| 2 | Invalid command line |
| 3 | Declared loss: the values differ and the converted file declares a lossy compression |
| 4 | Undeclared loss: the values differ and the converted file does not declare it |
| 5 | Incomparable: the two files do not hold the same image shape |

## Library

```toml
[dependencies]
dcmproof = "0.1"
```

```rust,no_run
fn main() -> Result<(), dcmproof::Error> {
    let report = dcmproof::compare_files("original.dcm", "converted.dcm")?;
    match report.verdict {
        dcmproof::Verdict::Identical { .. } => println!("lossless"),
        _ => println!("{:?}", report.verdict),
    }
    Ok(())
}
```

## Transfer syntaxes

Pixel data is decoded by [dicom-rs](https://github.com/Enet4/dicom-rs).

| Transfer syntax | 0.1 |
|---|---|
| Implicit and Explicit VR Little Endian, Explicit VR Big Endian, Deflated | Yes |
| RLE Lossless | Yes, 8 and 16 bits |
| JPEG Lossless, JPEG Baseline, JPEG Extended | Yes |
| JPEG 2000, HTJ2K | Not yet: see [docs/architecture.md](docs/architecture.md#decoders) |
| JPEG-LS, JPEG XL | Not yet |

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately, as described in [SECURITY.md](SECURITY.md). **Never attach a file holding real patient data**, in an issue or anywhere else.

## License

[MIT](LICENSE)
