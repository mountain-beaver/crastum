//! Parameters of the pedagogy rules (docs/proposals/atlas-tutor, DECISIONS section 5,
//! P-01 to P-19). Every value is a hypothesis of the pilot. Values are passed to the
//! rules as an argument and are never stored in a learner's data; a record that depends
//! on them will name [`PARAMS_VERSION`] (the first such record comes with the evidence log),
//! so that data of different versions can be told apart.
//!
//! A package adds the parameters it uses; nothing is listed here before a rule reads it.

/// Version of the parameter set. Raised whenever a value changes.
pub const PARAMS_VERSION: u32 = 1;

/// The parameter set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// P-07: guiding replies of the tutor per task.
    pub guiding_turns: u32,
    /// P-03 as a count: the smallest guess space of a primary form at which one
    /// correct first submission counts as strong evidence (a chance of 0.05).
    pub strong_guess_space: u64,
    /// P-19: unseen structure keys of a primary form kept back for delayed checks.
    pub held_keys: usize,
}

impl Params {
    /// The values of the pilot.
    pub const PILOT: Params = Params {
        guiding_turns: 2,
        strong_guess_space: 20,
        held_keys: 4,
    };
}

impl Default for Params {
    fn default() -> Params {
        Params::PILOT
    }
}
