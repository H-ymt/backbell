use bling_lib::testing::{
    issue_url, notification_target_url, parse_notifications, poll_once, unread_only, BacklogClient,
    DedupState, PollStatusKind, Settings,
};
use serde_json::json;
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
    assert_eq!(auth.kind(), PollStatusKind::AuthError);

    let limited = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(limited.kind(), PollStatusKind::RateLimited);
}

#[tokio::test]
async fn missing_api_key_does_not_call_network() {
    let client = BacklogClient::new(Some("http://127.0.0.1:9".into())).unwrap();
    let mut settings = settings_for("globetails.backlog.jp");
    settings.api_key.clear();
    let mut dedup = DedupState::default();
    let err = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(err.kind(), PollStatusKind::MissingKey);
}

#[test]
fn parse_and_unread_filter_are_exported() {
    let body = r#"[{"id":1,"alreadyRead":false,"reason":1,"issue":{"issueKey":"A-1","summary":"x"}}]"#;
    let parsed = parse_notifications(body).unwrap();
    assert_eq!(unread_only(parsed).len(), 1);
}
