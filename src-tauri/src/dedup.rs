use crate::backlog::Notification;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DedupState {
    /// これまでに未読として受け取った id。`None` なら次の確認では記録だけして通知しない。
    /// 旧版の `known_ids` は最新 20 件の未読しか含まず、21 件目以降の古い未読を
    /// 新着と区別できないので、引き継がずに `None` として読む。
    pub seen_ids: Option<BTreeSet<u64>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupResult {
    pub baseline_recorded: bool,
    pub new_notifications: Vec<Notification>,
}

impl DedupState {
    pub fn apply(&mut self, unread: &[Notification]) -> DedupResult {
        let Some(seen_ids) = &mut self.seen_ids else {
            self.seen_ids = Some(unread.iter().map(|item| item.id).collect());
            return DedupResult {
                baseline_recorded: true,
                new_notifications: Vec::new(),
            };
        };

        let mut new_notifications = Vec::new();
        for item in unread {
            if seen_ids.insert(item.id) {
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
            project: None,
            issue: None,
            comment: None,
            repository: None,
            pull_request: None,
            pull_request_comment: None,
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
        let mut state = DedupState::default();
        state.apply(&[]);
        let result = state.apply(&[note(9), note(9)]);
        assert_eq!(result.new_notifications.len(), 1);
    }
}
