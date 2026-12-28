use bling_lib::testing::{
    issue_url, notification_target_url, parse_notifications, poll_once, unread_only, BacklogClient,
    DedupState, PersistedState, PollCoordinator, PollCycleReport, PollTrigger, RuntimeState,
    Settings, SharedState,
};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn settings_for(host: &str) -> Settings {
    Settings {
        host: host.to_string(),
        api_key: "test-api-key-not-real".into(),
        poll_interval_secs: 60,
        first_run_test_notification: false,
    }
}

fn notification(id: u64, already_read: bool, issue_key: Option<&str>) -> serde_json::Value {
    json!({
        "id": id,
        "alreadyRead": already_read,
        "reason": 2,
        "issue": issue_key.map(|key| json!({
            "issueKey": key,
            "summary": format!("summary-{id}")
        })),
        "created": "2026-01-01T00:00:00Z"
    })
}

#[tokio::test]
async fn polling_detects_only_new_notifications_and_builds_urls() {
    let server = MockServer::start().await;
    let host = "globetails.backlog.jp";

    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .and(query_param("count", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            notification(10, false, Some("PROJ-1")),
            notification(11, true, Some("PROJ-2"))
        ])))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .and(query_param("count", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            notification(12, false, Some("PROJ-3")),
            notification(10, false, Some("PROJ-1")),
            notification(11, true, Some("PROJ-2"))
        ])))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .and(query_param("count", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            notification(12, false, Some("PROJ-3")),
            notification(10, false, Some("PROJ-1"))
        ])))
        .mount(&server)
        .await;

    let client = BacklogClient::new(Some(server.uri())).unwrap();
    let settings = settings_for(host);
    let mut dedup = DedupState::default();

    let first = poll_once(&client, &settings, &mut dedup).await.unwrap();
    assert!(first.baseline_recorded);
    assert!(first.new_notifications.is_empty());
    assert_eq!(first.unread.len(), 1);
    assert_eq!(first.unread[0].id, 10);

    let second = poll_once(&client, &settings, &mut dedup).await.unwrap();
    assert!(!second.baseline_recorded);
    assert_eq!(second.new_notifications.len(), 1);
    assert_eq!(second.new_notifications[0].id, 12);
    let url = notification_target_url(host, &second.new_notifications[0]).unwrap();
    assert_eq!(url, "https://globetails.backlog.jp/view/PROJ-3");

    let third = poll_once(&client, &settings, &mut dedup).await.unwrap();
    assert!(third.new_notifications.is_empty());
    assert_eq!(issue_url(host, "PROJ-3").unwrap(), url);
}

#[tokio::test]
async fn auth_and_rate_limit_errors_are_classified() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(ResponseTemplate::new(401))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(ResponseTemplate::new(429))
        .mount(&server)
        .await;

    let client = BacklogClient::new(Some(server.uri())).unwrap();
    let settings = settings_for("globetails.backlog.jp");
    let mut dedup = DedupState::default();

    let auth = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(auth.kind(), "auth_error");

    let limited = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(limited.kind(), "rate_limited");
}

#[tokio::test]
async fn missing_api_key_does_not_call_network() {
    let client = BacklogClient::new(Some("http://127.0.0.1:9".into())).unwrap();
    let mut settings = settings_for("globetails.backlog.jp");
    settings.api_key.clear();
    let mut dedup = DedupState::default();
    let err = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(err.kind(), "missing_key");
}

#[test]
fn parse_and_unread_filter_are_exported() {
    let body = r#"[{"id":1,"alreadyRead":false,"reason":1,"issue":{"issueKey":"A-1","summary":"x"}}]"#;
    let parsed = parse_notifications(body).unwrap();
    assert_eq!(unread_only(parsed).len(), 1);
}

fn shared_state_for(server_uri: String, dir: std::path::PathBuf, paused: bool) -> SharedState {
    let mut runtime = RuntimeState::new(dir).unwrap();
    runtime.settings = settings_for("globetails.backlog.jp");
    runtime.client = BacklogClient::new(Some(server_uri)).unwrap();
    runtime.persisted = PersistedState {
        dedup: DedupState {
            known_ids: BTreeSet::from([10]),
            baseline_done: true,
        },
        paused,
    };
    Arc::new(Mutex::new(runtime))
}

#[tokio::test]
async fn concurrent_poll_cycles_emit_new_notification_only_once() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(80))
                .set_body_json(json!([
                    notification(12, false, Some("PROJ-3")),
                    notification(10, false, Some("PROJ-1"))
                ])),
        )
        .mount(&server)
        .await;

    let tmp = tempfile::tempdir().unwrap();
    let state = shared_state_for(server.uri(), tmp.path().to_path_buf(), false);
    let coordinator = Arc::new(PollCoordinator::new());

    let (first, second) = tokio::join!(
        coordinator.run_cycle(&state, PollTrigger::Auto, || async {}),
        coordinator.run_cycle(&state, PollTrigger::Manual, || async {}),
    );

    let mut emitted_ids = Vec::new();
    for report in [first, second] {
        if let PollCycleReport::Completed(outcome) = report {
            emitted_ids.extend(outcome.new_notifications.into_iter().map(|item| item.id));
        }
    }

    assert_eq!(
        emitted_ids,
        vec![12],
        "overlapping polls must notify each new id at most once"
    );
}

#[tokio::test]
async fn pausing_during_in_flight_poll_preserves_paused_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(40))
                .set_body_json(json!([notification(10, false, Some("PROJ-1"))])),
        )
        .mount(&server)
        .await;

    let tmp = tempfile::tempdir().unwrap();
    let state = shared_state_for(server.uri(), tmp.path().to_path_buf(), false);
    let coordinator = PollCoordinator::new();

    let state_for_hook = state.clone();
    let report = coordinator
        .run_cycle(&state, PollTrigger::Auto, || async move {
            let mut guard = state_for_hook.lock().await;
            guard.persisted.paused = true;
            guard.status.paused = true;
            guard.status.kind = "paused".into();
        })
        .await;

    assert!(matches!(report, PollCycleReport::Completed(_)));
    let guard = state.lock().await;
    assert!(guard.persisted.paused);
    assert!(
        guard.status.paused,
        "poll completion must not clobber paused=true toggled mid-request"
    );
    assert_eq!(guard.status.kind, "paused");
    assert_eq!(guard.status.tray_label, "一時停止中");
}

#[tokio::test]
async fn auto_poll_skips_while_paused_but_manual_poll_runs() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!([notification(12, false, Some("PROJ-3"))])),
        )
        .expect(1)
        .mount(&server)
        .await;

    let tmp = tempfile::tempdir().unwrap();
    let state = shared_state_for(server.uri(), tmp.path().to_path_buf(), true);
    let coordinator = PollCoordinator::new();

    let auto_report = coordinator
        .run_cycle(&state, PollTrigger::Auto, || async {})
        .await;
    assert!(matches!(auto_report, PollCycleReport::SkippedPaused));

    let manual_report = coordinator
        .run_cycle(&state, PollTrigger::Manual, || async {})
        .await;
    match manual_report {
        PollCycleReport::Completed(outcome) => {
            assert_eq!(outcome.new_notifications.len(), 1);
            assert_eq!(outcome.new_notifications[0].id, 12);
        }
        other => panic!("expected Completed for manual poll while paused, got {other:?}"),
    }
    let guard = state.lock().await;
    assert!(guard.status.paused);
    assert_eq!(guard.status.kind, "paused");
}
