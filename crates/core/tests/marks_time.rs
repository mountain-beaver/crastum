//! Outside `src`: the core itself reads no clock (`gate_mvp2_pure_core`).

use atlas_core::marks::strip;
use std::time::Instant;

#[test]
fn a_reply_full_of_openers_is_read_once() {
    for piece in ["[[1:", "\\hl{1}{", "]]", "`", "{", "\\hl   ", "[[1:x]]"] {
        let long = piece.repeat(200_000 / piece.len());
        let start = Instant::now();
        let _ = strip(&long);
        assert!(start.elapsed().as_secs() < 5, "{piece}");
    }
}
