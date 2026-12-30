use backbell_lib::testing::{
    issue_url, load_persisted_state, notification_target_url, parse_notifications, poll_if_changed,
    poll_once, unread_only, BacklogClient, DedupState, PollStatusKind, Settings,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn settings_for(host: &str) -> Settings {
    Settings {
        host: host.to_string(),
        api_key: "test-api-key-not-real".into(),
        poll_interval_secs: 60,
        ..Settings::default()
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
    let host = "example.backlog.jp";

    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            notification(10, false, Some("PROJ-1")),
            notification(11, true, Some("PROJ-2"))
        ])))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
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
    assert_eq!(url, "https://example.backlog.jp/view/PROJ-3");

    let third = poll_once(&client, &settings, &mut dedup).await.unwrap();
    assert!(third.new_notifications.is_empty());
    assert_eq!(issue_url(host, "PROJ-3").unwrap(), url);
}

/// 新しい順に並べたお知らせを、Backlog と同じように `count` 件（省略時 20、上限 100）まで返す。
async fn serve_notifications(newest_first: Vec<serde_json::Value>) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v2/notifications"))
        .respond_with(move |request: &Request| {
            let count = request
                .url
                .query_pairs()
                .find(|(name, _)| name == "count")
                .map_or(20, |(_, value)| value.parse::<usize>().unwrap());
            assert!(count <= 100);
            let page: Vec<_> = newest_first.iter().take(count).collect();
            ResponseTemplate::new(200).set_body_json(page)
        })
        .mount(&server)
        .await;
    server
}

/// `newest` から 1 までのお知らせのうち、`unread` だけを未読にする。
fn notifications_down_from(newest: u64, unread: &[u64]) -> Vec<serde_json::Value> {
    (1..=newest)
        .rev()
        .map(|id| notification(id, !unread.contains(&id), Some("PROJ-1")))
        .collect()
}

fn ids(notifications: &[backbell_lib::testing::Notification]) -> Vec<u64> {
    notifications.iter().map(|item| item.id).collect()
}

#[tokio::test]
async fn unread_within_latest_100_are_all_listed() {
    let server = serve_notifications(notifications_down_from(100, &[100, 80, 1])).await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();

    let outcome = poll_once(
        &client,
        &settings_for("example.backlog.jp"),
        &mut DedupState::default(),
    )
    .await
    .unwrap();

    assert_eq!(ids(&outcome.unread), vec![100, 80, 1]);
}

#[tokio::test]
async fn old_unread_are_not_notified_after_upgrading_from_20_item_version() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        r#"{"dedup":{"known_ids":[100],"baseline_done":true},"paused":true,"pausedUntil":null}"#,
    )
    .unwrap();
    let mut state = load_persisted_state(dir.path());
    assert!(state.paused);
    let settings = settings_for("example.backlog.jp");

    let server = serve_notifications(notifications_down_from(100, &[100, 80, 1])).await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();
    let upgraded = poll_once(&client, &settings, &mut state.dedup).await.unwrap();
    assert_eq!(ids(&upgraded.new_notifications), Vec::<u64>::new());

    let server = serve_notifications(notifications_down_from(101, &[101, 100, 80])).await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();
    let next = poll_once(&client, &settings, &mut state.dedup).await.unwrap();
    assert_eq!(ids(&next.new_notifications), vec![101]);
}

#[tokio::test]
async fn full_list_is_fetched_only_when_a_new_notification_arrives() {
    let client_for = |server: &MockServer| BacklogClient::new(Some(server.uri())).unwrap();
    let settings = settings_for("example.backlog.jp");
    let mut dedup = DedupState::default();

    let server = serve_notifications(notifications_down_from(100, &[100, 80])).await;
    let client = client_for(&server);
    let last = poll_once(&client, &settings, &mut dedup).await.unwrap().full_check;
    let unchanged = poll_if_changed(&client, &settings, &mut dedup, last).await.unwrap();
    assert!(unchanged.is_none());
    let counts: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .flat_map(|request| request.url.query_pairs().into_owned().collect::<Vec<_>>())
        .filter(|(name, _)| name == "count")
        .map(|(_, value)| value)
        .collect();
    assert_eq!(counts, ["100", "1"]);

    // 前回の確認から 2 件増え、1 件はほかの端末で既読になった。
    let server = serve_notifications(notifications_down_from(102, &[102, 101, 80])).await;
    let changed = poll_if_changed(&client_for(&server), &settings, &mut dedup, last)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ids(&changed.new_notifications), vec![102, 101]);
    assert_eq!(ids(&changed.unread), vec![102, 101, 80]);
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
    let settings = settings_for("example.backlog.jp");
    let mut dedup = DedupState::default();

    let auth = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(auth.kind(), PollStatusKind::AuthError);

    let limited = poll_once(&client, &settings, &mut dedup).await.unwrap_err();
    assert_eq!(limited.kind(), PollStatusKind::RateLimited);
}

#[tokio::test]
async fn redirect_does_not_reach_another_host() {
    let outside = MockServer::start().await;
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(302).insert_header("Location", outside.uri()))
        .mount(&server)
        .await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();

    let err = poll_once(
        &client,
        &settings_for("example.backlog.jp"),
        &mut DedupState::default(),
    )
    .await
    .unwrap_err();

    assert_eq!(err.to_string(), "Backlog API エラー (HTTP 302)");
    assert!(outside.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn oversized_response_is_rejected() {
    let server = MockServer::start().await;
    let body = format!("[]{}", " ".repeat(32 * 1024 * 1024));
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();

    let err = poll_once(
        &client,
        &settings_for("example.backlog.jp"),
        &mut DedupState::default(),
    )
    .await
    .unwrap_err();

    assert_eq!(err.to_string(), "Backlog の応答が大きすぎます");
}

#[tokio::test]
async fn mark_as_read_posts_once_to_that_notification_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();

    client
        .mark_as_read("example.backlog.jp", "test-api-key-not-real", 12)
        .await
        .unwrap();

    let requests: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| {
            let query = request.url.query().unwrap_or_default();
            format!("{} {}?{query}", request.method, request.url.path())
        })
        .collect();
    assert_eq!(
        requests,
        ["POST /api/v2/notifications/12/markAsRead?apiKey=test-api-key-not-real"]
    );
}

#[tokio::test]
async fn mark_as_read_classifies_auth_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let client = BacklogClient::new(Some(server.uri())).unwrap();

    let err = client
        .mark_as_read("example.backlog.jp", "test-api-key-not-real", 12)
        .await
        .unwrap_err();

    assert_eq!(err.kind(), PollStatusKind::AuthError);
}

#[tokio::test]
async fn network_error_log_label_does_not_reveal_the_destination() {
    let client = BacklogClient::new(Some("http://127.0.0.1:9".into())).unwrap();
    let err = poll_once(
        &client,
        &settings_for("example.backlog.jp"),
        &mut DedupState::default(),
    )
    .await
    .unwrap_err();

    assert!(err.to_string().contains("127.0.0.1"), "文言に接続先が入る前提");
    assert_eq!(err.log_label(), "通信エラー");
}

#[tokio::test]
async fn missing_api_key_does_not_call_network() {
    let client = BacklogClient::new(Some("http://127.0.0.1:9".into())).unwrap();
    let mut settings = settings_for("example.backlog.jp");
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
