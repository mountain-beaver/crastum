//! The local log: rotation, what a field can carry, and the panic hook.

mod common;

use std::time::Duration;

use atlas_desktop::log::{self, LOG_DIR, LOG_FILE, Logger, MAX_FILE_BYTES, Value};
use common::temp_dir;

#[test]
fn rotation_keeps_three_private_files_below_the_limit() {
    let dir = temp_dir("log-rotate");
    let logger = Logger::new(&dir);
    // About four files' worth of lines.
    for n in 0..40_000u32 {
        logger.event(
            "filler",
            &[("n", n.into()), ("pad", "xxxxxxxxxxxxxxxx".into())],
        );
    }
    let logs = dir.join(LOG_DIR);
    let mut names: Vec<String> = std::fs::read_dir(&logs)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [LOG_FILE, "crastum.log.1", "crastum.log.2"].map(str::to_owned)
    );
    for name in &names {
        let meta = std::fs::metadata(logs.join(name)).unwrap();
        assert!(meta.len() <= MAX_FILE_BYTES, "{name}");
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777,
            0o600
        );
    }
    #[cfg(unix)]
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&logs).unwrap().permissions())
            & 0o777,
        0o700
    );
    // Oldest first, newest last.
    let files = logger.files();
    assert_eq!(files[0].0, "crastum.log.2");
    assert!(files[2].1.contains("n=39999 "));
}

#[test]
fn a_value_that_is_not_a_code_is_logged_as_other() {
    let long = "a".repeat(65);
    for bad in [
        "",
        "Upper",
        "two words",
        "/home/alice",
        "sk-abc",
        "é",
        long.as_str(),
    ] {
        assert_eq!(Value::code(bad).to_string(), "other", "{bad:?}");
    }
    assert_eq!(Value::code("not_found_2").to_string(), "not_found_2");
    assert_eq!(
        Value::from(Duration::from_millis(1500)).to_string(),
        "1500ms"
    );
    assert_eq!(Value::from(true).to_string(), "true");
}

#[test]
fn a_write_failure_is_ignored() {
    let dir = temp_dir("log-fail");
    std::fs::write(dir.join(LOG_DIR), "a file where the folder should be").unwrap();
    let logger = Logger::new(&dir);
    logger.event("nothing", &[]);
    assert!(logger.files().is_empty());
}

#[test]
fn source_paths_never_name_a_folder_of_the_machine() {
    for (from, to) in [
        ("desktop/src/log.rs", "desktop/src/log.rs"),
        (
            "/home/alice/.cargo/registry/src/index.crates.io-1/tauri-2.0.0/src/app.rs",
            "tauri-2.0.0/src/app.rs",
        ),
        (
            r"C:\Users\Alice\.cargo\registry\src\index.crates.io-1\tao-1.0.0\src\lib.rs",
            "tao-1.0.0/src/lib.rs",
        ),
        (
            "/rustc/abc123/library/std/src/io.rs",
            "library/std/src/io.rs",
        ),
        ("/home/alice/project/src/main.rs", "main.rs"),
    ] {
        assert_eq!(log::source_path(from), to);
    }
}

#[test]
fn a_panic_is_logged_by_place_without_its_message() {
    let dir = temp_dir("log-panic");
    log::init(&dir);
    log::install_panic_hook();
    let r = std::panic::catch_unwind(|| panic!("CANARY-PANIC-TEXT /home/alice"));
    assert!(r.is_err());
    let text = std::fs::read_to_string(dir.join(LOG_DIR).join(LOG_FILE)).unwrap();
    let line = text.lines().find(|l| l.contains(" panic ")).unwrap();
    assert!(line.contains("file=desktop/tests/log.rs line="), "{line}");
    assert!(!text.contains("CANARY"), "{text}");
}
