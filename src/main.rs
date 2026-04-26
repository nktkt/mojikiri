use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use mojikiri::{archive, filename, text, NormalizationForm};

#[derive(Parser)]
#[command(name = "mojikiri", version, about = "Cross-platform mojibake fixer")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Detect and convert a text file's encoding to UTF-8
    Fix {
        /// Input file
        input: PathBuf,
        /// Output file (defaults to overwriting input)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Force a source encoding (e.g. shift_jis, euc-jp, cp932) instead of auto-detecting
        #[arg(long)]
        from: Option<String>,
        /// Also try to recover double-encoded UTF-8 (UTF-8-as-Latin1) mojibake
        #[arg(long)]
        recover: bool,
        /// Print what would change without writing
        #[arg(long)]
        dry_run: bool,
    },
    /// Detect a text file's encoding without modifying it
    Detect {
        input: PathBuf,
    },
    /// Repair garbled filenames inside a ZIP archive
    FixZip {
        /// Input ZIP file
        input: PathBuf,
        /// Output ZIP file
        #[arg(short, long)]
        output: PathBuf,
        /// Source encoding to assume for filenames (default: cp932)
        #[arg(long, default_value = "cp932")]
        from: String,
        /// Print what would change without writing
        #[arg(long)]
        dry_run: bool,
    },
    /// Rename files in a directory tree (NFD → NFC normalization, optional mojibake fix)
    FixNames {
        /// Root directory
        root: PathBuf,
        /// Target normalization form
        #[arg(long, default_value = "nfc")]
        normalize: String,
        /// Also try to fix mojibake in filenames using this source encoding
        #[arg(long)]
        from: Option<String>,
        /// Print what would change without renaming
        #[arg(long)]
        dry_run: bool,
    },
}

fn parse_norm(s: &str) -> Result<NormalizationForm> {
    match s.to_ascii_lowercase().as_str() {
        "nfc" => Ok(NormalizationForm::Nfc),
        "nfd" => Ok(NormalizationForm::Nfd),
        other => anyhow::bail!("unknown normalization form: {other} (expected nfc or nfd)"),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Fix { input, output, from, recover, dry_run } => {
            let report = text::fix_file(&input, output.as_deref(), from.as_deref(), recover, dry_run)?;
            println!("{report}");
        }
        Command::Detect { input } => {
            let info = text::detect_file(&input)?;
            println!("{info}");
        }
        Command::FixZip { input, output, from, dry_run } => {
            let report = archive::fix_zip(&input, &output, &from, dry_run)?;
            println!("{report}");
        }
        Command::FixNames { root, normalize, from, dry_run } => {
            let form = parse_norm(&normalize)?;
            let report = filename::fix_names(&root, form, from.as_deref(), dry_run)?;
            println!("{report}");
        }
    }
    Ok(())
}
