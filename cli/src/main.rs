//! Command-line interface of dcmproof.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use dcmproof::{Finding, ImageSummary, Report, Verdict};

const EXIT_CODES: &str = "\
Exit codes:
  0  identical pixels
  1  error: a file could not be read or decoded
  2  invalid command line
  3  declared loss: the values differ and the converted file declares a lossy compression,
     by Lossy Image Compression 01 or by a transfer syntax that is always lossy
  4  undeclared loss: the values differ and the converted file does not declare it
  5  incomparable: the two files do not hold the same image shape";

/// Checks what a DICOM conversion did to the pixels.
///
/// dcmproof is a verification tool, not a medical device.
#[derive(Parser)]
#[command(name = "dcmproof", version, after_help = EXIT_CODES)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compares the pixels of an original DICOM file and of its converted version.
    Compare {
        /// The original file.
        original: PathBuf,
        /// The converted file.
        converted: PathBuf,
        /// Prints the full report as JSON.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Compare { original, converted, json } => match dcmproof::compare_files(&original, &converted) {
            Ok(report) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&report).expect("a report always serializes"));
                } else {
                    print!("{}", text(&report));
                }
                ExitCode::from(exit_code(&report.verdict))
            }
            Err(error) => {
                eprint!("{}", error_text(&error));
                ExitCode::from(1)
            }
        },
    }
}

/// The error, then each of its causes on its own line. The message of a dcmproof error already ends with its direct
/// cause; the deeper causes say why, for example which feature of the file the decoder does not support.
fn error_text(error: &dcmproof::Error) -> String {
    let mut out = format!("error: {error}\n");
    let mut cause = std::error::Error::source(error).and_then(std::error::Error::source);
    while let Some(current) = cause {
        out.push_str(&format!("  caused by: {current}\n"));
        cause = current.source();
    }
    out
}

fn exit_code(verdict: &Verdict) -> u8 {
    match verdict {
        Verdict::Identical { .. } => 0,
        Verdict::DeclaredLoss { .. } => 3,
        Verdict::UndeclaredLoss { .. } => 4,
        Verdict::Incomparable { .. } => 5,
    }
}

fn text(report: &Report) -> String {
    let mut out = String::new();
    out.push_str(&image(" original", &report.original));
    out.push_str(&image("converted", &report.converted));
    let verdict = match &report.verdict {
        Verdict::Identical { samples } => format!("IDENTICAL: {samples} samples compared, all equal"),
        Verdict::DeclaredLoss { difference } => format!("DECLARED LOSS: {}", self::difference(difference)),
        Verdict::UndeclaredLoss { difference } => format!("UNDECLARED LOSS: {}", self::difference(difference)),
        Verdict::Incomparable { reason } => format!("INCOMPARABLE: {reason}"),
    };
    out.push_str(&format!("  verdict  {verdict}\n"));
    for finding in &report.findings {
        out.push_str(&format!("  warning  {}\n", self::finding(finding)));
    }
    out
}

fn image(label: &str, summary: &ImageSummary) -> String {
    let syntax = summary.transfer_syntax_name.unwrap_or(&summary.transfer_syntax_uid);
    let frames = if summary.frames == 1 { "1 frame".to_owned() } else { format!("{} frames", summary.frames) };
    let sign = if summary.signed { "signed" } else { "unsigned" };
    let lossy = match summary.lossy_image_compression.as_deref() {
        Some(value) => format!(", Lossy Image Compression {value}"),
        None => String::new(),
    };
    format!(
        "{label}  {}\n           {syntax}, {} x {}, {frames}, {} {}, {} bits allocated, {} stored, {sign}{lossy}\n           \
         pixel fingerprint {}\n",
        summary.path,
        summary.columns,
        summary.rows,
        summary.samples_per_pixel,
        summary.photometric_interpretation,
        summary.bits_allocated,
        summary.bits_stored,
        summary.pixel_fingerprint,
    )
}

fn difference(difference: &dcmproof::Difference) -> String {
    let first = &difference.first;
    format!(
        "{} of {} samples differ, max |difference| {}, mean |difference| {:.4}, PSNR {:.2} dB; first at frame {}, row \
         {}, column {}, sample {}: {} -> {}",
        difference.differing_samples,
        difference.total_samples,
        difference.max_abs_difference,
        difference.mean_abs_difference,
        difference.psnr_db,
        first.frame,
        first.row,
        first.column,
        first.sample,
        first.original,
        first.converted,
    )
}

fn finding(finding: &Finding) -> String {
    match finding {
        Finding::LossyFlagReset { converted_value } => format!(
            "the original declares a lossy compression (Lossy Image Compression 01), the converted file no longer does \
             ({})",
            converted_value.as_deref().unwrap_or("attribute absent")
        ),
        Finding::LossyFlagMissing { converted_value } => format!(
            "the image went through a transfer syntax that is always lossy, but the converted file does not declare it \
             with Lossy Image Compression 01 ({})",
            converted_value.as_deref().unwrap_or("attribute absent")
        ),
        Finding::OriginalExceedsBitsStored { samples } => {
            format!("{samples} samples of the original need more bits than its Bits Stored")
        }
        Finding::ConvertedExceedsBitsStored { samples } => {
            format!("{samples} samples of the converted file need more bits than its Bits Stored")
        }
        // A finding added to the library before this match is updated.
        other => format!("{other:?}"),
    }
}
