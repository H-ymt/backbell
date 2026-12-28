use crate::backlog::Notification;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DedupState {
    pub known_ids: BTreeSet<u64>,
    pub baseline_done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupResult {
    pub baseline_recorded: bool,
    pub new_notifications: Vec<Notification>,
}

impl DedupState {
    pub fn apply(&mut self, unread: &[Notification]) -> DedupResult {
        if !self.baseline_done {
            for item in unread {
                self.known_ids.insert(item.id);
            }
            self.baseline_done = true;
            return DedupResult {
                baseline_recorded: true,
                new_notifications: Vec::new(),
            };
        }

        let mut new_notifications = Vec::new();
        for item in unread {
            if self.known_ids.insert(item.id) {
                new_notifications.push(item.clone());
            }
        }
        DedupResult {
            baseline_recorded: false,
            new_notifications,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backlog::Notification;

    fn note(id: u64) -> Notification {
        Notification {
            id,
            already_read: false,
            reason: 1,
            issue: None,
            comment: None,
            sender: None,
            created: None,
        }
    }

    #[test]
    fn first_poll_records_baseline_without_emitting() {
        let mut state = DedupState::default();
        let result = state.apply(&[note(1), note(2)]);
        assert!(result.baseline_recorded);
        assert!(result.new_notifications.is_empty());
        assert!(state.known_ids.contains(&1));
        assert!(state.known_ids.contains(&2));
        assert!(state.baseline_done);
    }

    #[test]
    fn later_polls_emit_only_unknown_ids() {
        let mut state = DedupState::default();
        state.apply(&[note(1), note(2)]);

        let second = state.apply(&[note(2), note(3)]);
        assert!(!second.baseline_recorded);
        assert_eq!(second.new_notifications.len(), 1);
        assert_eq!(second.new_notifications[0].id, 3);

        let third = state.apply(&[note(2), note(3)]);
        assert!(third.new_notifications.is_empty());
    }

    #[test]
    fn duplicate_ids_in_one_payload_are_emitted_once() {
        let mut state = DedupState {
            baseline_done: true,
            known_ids: BTreeSet::new(),
        };
        let result = state.apply(&[note(9), note(9)]);
        assert_eq!(result.new_notifications.len(), 1);
    }
}
