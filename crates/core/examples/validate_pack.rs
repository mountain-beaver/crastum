//! Pack validator for authors, the gate and the stage 05b prompt loop.
//!
//! ```text
//! cargo run -q -p atlas-core --example validate_pack -- FILE...   one JSON report per line
//! cargo run -q -p atlas-core --example validate_pack -- --codes   every issue code
//! ```
//!
//! Exit status: 0 when every file is a valid pack, 1 when any is invalid, 2 when a file
//! cannot be read or no file was given. The core itself does no I/O; this example reads
//! the files and hands the text to `Pack::check`.

use atlas_core::limits::MAX_PACK_BYTES;
use atlas_core::pack::{CheckOptions, Pack, all_codes};
use std::io::Read;
use std::process::ExitCode;

/// Reads at most one byte more than a pack may have, so a huge file or a device never
/// fills memory; the core then refuses the text as `too_large`.
fn read_bounded(path: &str) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_PACK_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: validate_pack [--authored | --expand] FILE... | --codes");
        return ExitCode::from(2);
    }
    if args == ["--codes"] {
        for code in all_codes() {
            println!("{code}");
        }
        return ExitCode::SUCCESS;
    }
    // `--authored` reads schema 3 as well (the profile of a pack shipped with Atlas).
    let expand = args.first().is_some_and(|a| a == "--expand");
    let authored = expand || args.first().is_some_and(|a| a == "--authored");
    let options = if authored {
        CheckOptions::AUTHORED
    } else {
        CheckOptions::default()
    };
    let mut invalid = false;
    for path in args.iter().skip(usize::from(authored)) {
        let text = match read_bounded(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{path}: {e}");
                return ExitCode::from(2);
            }
        };
        // `--expand FILE` prints every instance of every family, one JSON line each,
        // for an author to read. The lines contain the answers.
        if expand {
            match Pack::parse_with(&text, &CheckOptions::AUTHORED) {
                Ok(pack) => {
                    for task in pack.instances() {
                        println!("{}", serde_json::json!(task));
                    }
                }
                Err(e) => {
                    eprintln!("{path}: {:?}", e.problems());
                    invalid = true;
                }
            }
            continue;
        }
        let report = Pack::check_with(&text, &options);
        invalid |= !report.valid;
        println!("{}", serde_json::json!({ "file": path, "report": report }));
    }
    if invalid {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
