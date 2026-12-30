use crate::backlog::Notification;
use crate::poller::MAX_INDIVIDUAL_NOTIFICATIONS;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(60);

/// 続けて届くお知らせで通知が鳴り続けないよう、個別に出す数を 1 分ごとに抑える。
/// 超えた分はためておき、1 分たったらまとめて返す。
#[derive(Default)]
pub struct Throttle {
    window_start: Option<Instant>,
    shown_in_window: usize,
    /// 新しい順。
    held: Vec<Notification>,
}

impl Throttle {
    /// 新着を受け取り、今通知するものを返す。新着がなくても、ためた分を出すために確認のたびに呼ぶ。
    /// `is_unread` が偽のものは、待つ間に既読になったとみなして捨てる。
    pub fn admit(
        &mut self,
        mut new_notifications: Vec<Notification>,
        now: Instant,
        is_unread: impl Fn(u64) -> bool,
    ) -> Vec<Notification> {
        new_notifications.append(&mut self.held);
        new_notifications.retain(|item| is_unread(item.id));
        if new_notifications.is_empty() {
            return Vec::new();
        }
        let expired = self
            .window_start
            .is_none_or(|start| now.duration_since(start) >= WINDOW);
        if expired {
            self.window_start = Some(now);
            self.shown_in_window = 0;
        } else if self.shown_in_window + new_notifications.len() > MAX_INDIVIDUAL_NOTIFICATIONS {
            self.held = new_notifications;
            return Vec::new();
        }
        self.shown_in_window += new_notifications.len();
        new_notifications
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backlog::parse_notifications;

    fn arrive(ids: &[u64]) -> Vec<Notification> {
        let items: Vec<String> = ids
            .iter()
            .map(|id| format!(r#"{{"id":{id},"alreadyRead":false,"reason":2}}"#))
            .collect();
        parse_notifications(&format!("[{}]", items.join(","))).unwrap()
    }

    /// (経過秒, 届いた id) の順に渡し、それぞれの時点で通知した id を返す。
    fn shown(arrivals: &[(u64, &[u64])], is_unread: impl Fn(u64) -> bool) -> Vec<Vec<u64>> {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        arrivals
            .iter()
            .map(|(secs, ids)| {
                throttle
                    .admit(arrive(ids), start + Duration::from_secs(*secs), &is_unread)
                    .iter()
                    .map(|item| item.id)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn steady_arrivals_are_held_after_two_and_released_together_each_minute() {
        let result = shown(
            &[(0, &[1]), (10, &[2]), (20, &[3]), (30, &[4]), (50, &[5]), (60, &[]), (70, &[6]), (120, &[7])],
            |_| true,
        );
        let expected: [&[u64]; 8] = [&[1], &[2], &[], &[], &[], &[5, 4, 3], &[], &[7, 6]];
        assert_eq!(result, expected);
    }

    #[test]
    fn simultaneous_arrivals_are_shown_at_once_and_later_ones_wait() {
        let result = shown(&[(0, &[3, 2, 1]), (10, &[4]), (60, &[])], |_| true);
        let expected: [&[u64]; 3] = [&[3, 2, 1], &[], &[4]];
        assert_eq!(result, expected);
    }

    #[test]
    fn arrival_after_a_quiet_minute_is_shown_immediately() {
        let result = shown(&[(0, &[2, 1]), (90, &[3])], |_| true);
        let expected: [&[u64]; 2] = [&[2, 1], &[3]];
        assert_eq!(result, expected);
    }

    #[test]
    fn notification_read_while_held_is_never_shown() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        throttle.admit(arrive(&[2, 1]), start, |_| true);
        assert!(throttle.admit(arrive(&[4, 3]), start, |_| true).is_empty());
        let released = throttle.admit(Vec::new(), start + WINDOW, |id| id != 3);
        assert_eq!(released, arrive(&[4]));
    }
}
