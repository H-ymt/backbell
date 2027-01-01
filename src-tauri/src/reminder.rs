use crate::poller::OsNotification;
use chrono::{DateTime, Days, Duration, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const MORNING: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).unwrap();

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RemindWhen {
    InOneHour,
    TomorrowMorning,
}

impl RemindWhen {
    pub fn timestamp<Tz: TimeZone>(self, now: &DateTime<Tz>) -> i64 {
        let one_hour_later = now.clone() + Duration::hours(1);
        match self {
            Self::InOneHour => one_hour_later.timestamp(),
            Self::TomorrowMorning => (now.date_naive() + Days::new(1))
                .and_time(MORNING)
                .and_local_timezone(now.timezone())
                .earliest()
                // 夏時間の切り替えで、その時刻がない日。
                .unwrap_or(now.clone() + Duration::days(1))
                .timestamp(),
        }
    }
}

/// 出す通知は予約したときに決める。その時刻には、最新 100 件の一覧から外れていることがある。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reminder {
    pub id: u64,
    /// UNIX 時刻（秒）。
    pub at: i64,
    pub notification: OsNotification,
}

/// 再通知の予約。お知らせ 1 件に 1 つまで。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Reminders(Vec<Reminder>);

impl Reminders {
    pub fn set(&mut self, reminder: Reminder) {
        self.cancel(reminder.id);
        self.0.push(reminder);
    }

    /// 予約があれば取り消して `true` を返す。
    pub fn cancel(&mut self, id: u64) -> bool {
        let before = self.0.len();
        self.0.retain(|reminder| reminder.id != id);
        self.0.len() != before
    }

    pub fn cancel_read(&mut self, read_ids: &HashSet<u64>) {
        self.0.retain(|reminder| !read_ids.contains(&reminder.id));
    }

    pub fn next_at(&self) -> Option<i64> {
        self.0.iter().map(|reminder| reminder.at).min()
    }

    pub fn is_due(&self, now: i64) -> bool {
        self.next_at().is_some_and(|at| at <= now)
    }

    /// 時刻になった予約を取り除いて返す。取り除くので、再通知は 1 回だけになる。
    pub fn take_due(&mut self, now: i64) -> Vec<Reminder> {
        let (due, rest) = std::mem::take(&mut self.0)
            .into_iter()
            .partition(|reminder| reminder.at <= now);
        self.0 = rest;
        due
    }

    pub fn iter(&self) -> impl Iterator<Item = &Reminder> {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poller::ClickTarget;
    use chrono::FixedOffset;

    fn at(text: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(text).unwrap()
    }

    #[test]
    fn tomorrow_morning_is_nine_on_the_next_calendar_day() {
        let morning = |now| RemindWhen::TomorrowMorning.timestamp(&at(now));
        assert_eq!(morning("2026-12-31T18:30:00+09:00"), at("2027-01-01T09:00:00+09:00").timestamp());
        assert_eq!(morning("2027-01-01T00:10:00+09:00"), at("2027-01-02T09:00:00+09:00").timestamp());
    }

    fn reminder(id: u64, at: i64) -> Reminder {
        Reminder {
            id,
            at,
            notification: OsNotification {
                title: format!("通知 {id}"),
                body: String::new(),
                target: ClickTarget::Inbox,
            },
        }
    }

    fn taken(reminders: &mut Reminders, now: i64) -> Vec<u64> {
        reminders.take_due(now).iter().map(|it| it.id).collect()
    }

    #[test]
    fn each_reminder_is_taken_once_when_its_time_comes() {
        let mut reminders = Reminders::default();
        reminders.set(reminder(1, 100));
        reminders.set(reminder(2, 200));
        assert!(taken(&mut reminders, 99).is_empty());
        assert_eq!(taken(&mut reminders, 150), [1]);
        assert_eq!(taken(&mut reminders, 500), [2]);
        assert!(taken(&mut reminders, 500).is_empty());
    }

    #[test]
    fn reserving_again_replaces_the_previous_time() {
        let mut reminders = Reminders::default();
        reminders.set(reminder(1, 100));
        reminders.set(reminder(1, 200));
        assert!(taken(&mut reminders, 100).is_empty());
        assert_eq!(taken(&mut reminders, 200), [1]);
    }

    #[test]
    fn remind_when_matches_typescript_union() {
        let source = include_str!("../../src/types.ts");
        let union = source
            .split_once("export type RemindWhen =")
            .and_then(|(_, rest)| rest.split_once(';'))
            .expect("src/types.ts の RemindWhen")
            .0;
        let ts_values: Vec<String> =
            union.split('"').skip(1).step_by(2).map(str::to_owned).collect();
        let parsed: Vec<RemindWhen> = ts_values
            .iter()
            .map(|value| {
                serde_json::from_value(serde_json::Value::String(value.clone()))
                    .unwrap_or_else(|err| panic!("RemindWhen にない値 {value}: {err}"))
            })
            .collect();
        let expected = [RemindWhen::InOneHour, RemindWhen::TomorrowMorning];
        for variant in expected {
            match variant {
                RemindWhen::InOneHour | RemindWhen::TomorrowMorning => {}
            }
        }
        assert_eq!(parsed, expected);
    }
}
