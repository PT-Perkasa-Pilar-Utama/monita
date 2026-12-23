//! Who may send images now. An image waits in memory while it arrives and is compressed, so only a
//! few do at once (Q67).

use std::{
    collections::BTreeSet,
    sync::{Mutex, MutexGuard},
};

use tokio::sync::Semaphore;

/// Held on `AppState`.
pub struct Turns {
    /// Images in memory at once, over every request; the next one waits. The team has turns of its
    /// own, so reporters with slow connections never hold it up.
    pub(super) reports: Semaphore,
    pub(super) team: Semaphore,
    /// The ref IDs whose images are arriving. One form at a time each, so one ref ID never takes
    /// every turn.
    sending: Mutex<BTreeSet<i64>>,
}

impl Default for Turns {
    fn default() -> Self {
        Self {
            reports: Semaphore::new(3),
            team: Semaphore::new(2),
            sending: Mutex::default(),
        }
    }
}

/// A ref ID's form is being read. Dropping it ends the turn.
pub(super) struct Sending<'a> {
    turns: &'a Turns,
    pub ref_id: i64,
}

impl Turns {
    fn sending(&self) -> MutexGuard<'_, BTreeSet<i64>> {
        self.sending.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `None` while another form of this ref ID is being read.
    pub(super) fn start(&self, ref_id: i64) -> Option<Sending<'_>> {
        // Built only for a form that got the turn: dropping it ends the turn.
        self.sending().insert(ref_id).then(|| Sending {
            turns: self,
            ref_id,
        })
    }
}

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        self.turns.sending().remove(&self.ref_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ref_id_has_one_turn_until_it_ends_and_a_refusal_does_not_end_it() {
        let turns = Turns::default();
        let first = turns.start(1).unwrap();
        assert!(turns.start(1).is_none());
        assert!(turns.start(1).is_none());
        assert!(turns.start(2).is_some());
        drop(first);
        assert!(turns.start(1).is_some());
    }
}
