//! Read-only inspection for the gate and for support, without touching learner data.
//!
//! ```text
//! store_inspect <database file>                      status (versions, counts) as JSON
//! store_inspect <database file> --thread <id>        that thread's working state as JSON
//! store_inspect --check-export <export file>         validate a backup in a staging store
//! ```
//!
//! Exit codes: 0 ok, 1 refused or invalid (the typed error is printed), 2 usage.

use std::process::ExitCode;

use atlas_core::model::UtcMillis;
use atlas_store::Store;

fn fail(e: atlas_store::StoreError) -> ExitCode {
    eprintln!(
        "store_inspect: {} ({})",
        e,
        serde_json::to_string(&e).unwrap_or_default()
    );
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag, file] if flag == "--check-export" => {
            let text = match std::fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("store_inspect: cannot read the export file: {}", e.kind());
                    return ExitCode::from(1);
                }
            };
            match Store::stage_restore(&text, UtcMillis(0)) {
                Ok(staged) => {
                    println!(
                        "export valid: {}",
                        serde_json::to_string(staged.incoming()).unwrap_or_default()
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        [db] => {
            match Store::open_read_only(std::path::Path::new(db)).and_then(|mut s| s.status()) {
                Ok(status) => {
                    println!("{}", serde_json::to_string(&status).unwrap_or_default());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        [db, flag, thread] if flag == "--thread" => {
            match Store::open_read_only(std::path::Path::new(db))
                .and_then(|mut s| s.thread_state(thread))
            {
                Ok(state) => {
                    println!("{}", serde_json::to_string(&state).unwrap_or_default());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        _ => {
            eprintln!(
                "usage: store_inspect <db> [--thread <id>] | store_inspect --check-export <file>"
            );
            ExitCode::from(2)
        }
    }
}
