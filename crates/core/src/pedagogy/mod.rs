//! Pedagogy: what help a learner may get next on a task, decided in one place for
//! every host, provider and subject.
//!
//! Pure functions and plain data. A [`crate::session::Session`] owns the state and calls
//! these rules; hosts store the session and show what it returns.

pub mod capabilities;
pub mod episode;
pub mod ladder;
pub mod next_step;
