//! The daily copy of the learner's data, made beside the running app (docs/storage.md).

use std::path::Path;
use std::time::Duration;

use crate::log;
use crate::store::{AppStore, now};

/// After the start, so that the copy does not compete with the first screens.
const FIRST: Duration = Duration::from_secs(20);
/// How often a running app looks whether the copy of the day is due.
const AGAIN: Duration = Duration::from_secs(60 * 60);

/// Makes the copy of the day when it is due. A store that is not open (damaged, newer, in use)
/// is left alone. Nobody waits for it, and a failure stops nothing: the next look tries again.
pub fn once(store: &AppStore, dir: &Path) {
    if store.unavailable().is_some() {
        return;
    }
    match atlas_store::daily_copy(dir, now()) {
        Ok(Some(_)) => log::event("daily_copy", &[]),
        Ok(None) => {}
        Err(e) => {
            log::event("daily_copy_failed", &[("code", e.code().into())]);
            eprintln!("atlas-desktop: no daily copy error={}", e.code());
        }
    }
}

/// [`once`] now and every hour, for as long as the app runs. Call it on a thread of its own,
/// after the store was opened.
pub fn run(store: &AppStore, dir: &Path) {
    std::thread::sleep(FIRST);
    loop {
        once(store, dir);
        std::thread::sleep(AGAIN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Slot, open_store};
    use atlas_store::{BACKUP_DIR, Note, StoreError};

    #[test]
    fn the_running_app_makes_one_copy_and_a_shut_store_none() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/tmp"))
            .join(format!("daily-{}-{}", std::process::id(), now().0));
        let store = AppStore::new(Slot::Ready(Box::new(open_store(&dir, now()).unwrap())));
        let copies = || std::fs::read_dir(dir.join(BACKUP_DIR)).map_or(0, Iterator::count);
        once(&store, &dir);
        assert_eq!(copies(), 0, "nothing to keep yet");
        store
            .with(|s| {
                let note = Note {
                    id: "n-1".into(),
                    topic: None,
                    thread_id: None,
                    body: "a thought".into(),
                    updated_utc: 0,
                };
                s.note_save(&note, now())
            })
            .unwrap();
        let shut = AppStore::new(Slot::Unavailable(StoreError::Busy));
        once(&shut, &dir);
        assert_eq!(copies(), 0);
        once(&store, &dir);
        once(&store, &dir);
        assert_eq!(copies(), 1);
    }
}
