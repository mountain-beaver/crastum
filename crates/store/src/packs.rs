//! The packs this process has parsed. A pack is read far more often than it changes: the
//! review queue asks for every pack with a card, and checking a backup asks for the same few
//! again and again. All stores of the process share one memory, so the store that checks a
//! backup finds what the learner's own store has parsed.
//!
//! The key is the whole stored text. Another text, also under the same identifier and
//! revision, is another pack, so nothing ever has to be thrown out for being old.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use atlas_core::pack::{Pack, PackError};

/// Most packs and most bytes of text in one half of the memory.
const HALF_PACKS: usize = 1024;
const HALF_BYTES: usize = 16 * 1024 * 1024;

type Texts = HashMap<Arc<str>, Arc<Pack>>;

/// Two halves: what is used moves to `recent`; when that is full, what was not used since the
/// last time is forgotten. A queue that walks through every pack therefore keeps them all,
/// where dropping the oldest one by one would lose each pack just before it is asked for.
#[derive(Default)]
struct Parsed {
    recent: Texts,
    recent_bytes: usize,
    before: Texts,
}

impl Parsed {
    fn get(&mut self, text: &str) -> Option<Arc<Pack>> {
        if let Some(p) = self.recent.get(text) {
            return Some(p.clone());
        }
        let (text, p) = self.before.remove_entry(text)?;
        self.put(text, p.clone());
        Some(p)
    }

    fn put(&mut self, text: Arc<str>, pack: Arc<Pack>) {
        let full = self.recent.len() >= HALF_PACKS
            || self.recent_bytes.saturating_add(text.len()) > HALF_BYTES;
        if full {
            self.before = std::mem::take(&mut self.recent);
            self.recent_bytes = 0;
        }
        let bytes = text.len();
        if self.recent.insert(text, pack).is_none() {
            self.recent_bytes += bytes;
        }
    }
}

static PARSED: LazyLock<Mutex<Parsed>> = LazyLock::new(Mutex::default);

/// Runs `f` on the memory. A panic in between leaves at most a pack less in it.
fn memory<T>(f: impl FnOnce(&mut Parsed) -> T) -> T {
    f(&mut PARSED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// `Pack::parse(text)`, done once for a text. A text that does not parse is not remembered.
pub(crate) fn parsed(text: &str) -> Result<Arc<Pack>, PackError> {
    if let Some(p) = memory(|m| m.get(text)) {
        return Ok(p);
    }
    // Without the lock: two threads may parse the same text, none waits for another's.
    let pack = Arc::new(Pack::parse(text)?);
    memory(|m| m.put(text.into(), pack.clone()));
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use crate::learning::{load_pack, put_pack};
    use atlas_core::model::UtcMillis;

    const SINE: &str = include_str!("../../../packs/sine.json");

    fn pack() -> Arc<Pack> {
        Arc::new(Pack::parse(SINE).unwrap())
    }

    #[test]
    fn a_text_is_parsed_once_and_another_text_is_another_pack() {
        let first = parsed(SINE).unwrap();
        assert!(Arc::ptr_eq(&first, &parsed(SINE).unwrap()));
        let there = std::thread::spawn(|| parsed(SINE).unwrap()).join().unwrap();
        assert!(Arc::ptr_eq(&first, &there), "one memory for every thread");
        let other = SINE.replacen("\"title\"", " \"title\"", 1);
        assert!(!Arc::ptr_eq(&first, &parsed(&other).unwrap()));
        assert_eq!(parsed("{}").unwrap_err(), parsed("{}").unwrap_err());
    }

    fn store() -> Store {
        let mut s = Store::open_in_memory(UtcMillis(0)).unwrap();
        s.write(UtcMillis(0), |w| put_pack(w, &pack())).unwrap();
        s
    }

    #[test]
    fn two_stores_share_a_pack_and_a_damaged_one_is_still_found() {
        let (mut a, mut b) = (store(), store());
        let load = |s: &mut Store| s.read(|c| load_pack(c, "atlas.sine", 1));
        let first = load(&mut a).unwrap();
        assert!(Arc::ptr_eq(&first, &load(&mut b).unwrap()));
        // Another valid body under the digest of the first: read anew and refused.
        b.write(UtcMillis(1), |w| {
            w.execute("UPDATE pack SET body=replace(body, 'Sine', 'Sign')", [])?;
            Ok(())
        })
        .unwrap();
        let err = load(&mut b).unwrap_err();
        assert_eq!(err.code(), "corrupt");
        assert!(Arc::ptr_eq(&first, &load(&mut a).unwrap()));
    }

    #[test]
    fn a_walk_through_every_pack_finds_them_all_and_the_memory_stays_bounded() {
        let p = pack();
        let mut m = Parsed::default();
        let name = |i: usize| i.to_string();
        for i in 0..HALF_PACKS {
            m.put(name(i).into(), p.clone());
        }
        assert!((0..HALF_PACKS).all(|i| m.get(&name(i)).is_some()));
        // One more than a half: a walk in order still finds each of them, time after time.
        m.put(name(HALF_PACKS).into(), p.clone());
        for _ in 0..3 {
            assert!((0..=HALF_PACKS).all(|i| m.get(&name(i)).is_some()));
        }
        for i in 0..5 * HALF_PACKS {
            m.put(name(i).into(), p.clone());
            assert!(m.recent.len() <= HALF_PACKS && m.before.len() <= HALF_PACKS);
        }
        assert!(m.get(&name(0)).is_none(), "what nobody asked for is gone");
    }

    #[test]
    fn long_texts_count_by_their_bytes() {
        let p = pack();
        let mut m = Parsed::default();
        let half = "x".repeat(HALF_BYTES / 2);
        for i in 0..6 {
            m.put(format!("{i}{}", &half[1..]).into(), p.clone());
            assert!(m.recent_bytes <= HALF_BYTES);
            assert!(m.recent.len() <= 2 && m.before.len() <= 2);
        }
        let mut m = Parsed::default();
        m.put("same".into(), p.clone());
        m.put("same".into(), p);
        assert_eq!(m.recent_bytes, 4, "the same text again takes no more room");
    }
}
