use crate::error::ApiError;
use crate::urls::api_origin;
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Issue {
    #[serde(rename = "issueKey")]
    pub issue_key: String,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Comment {
    pub id: Option<u64>,
    pub content: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Project {
    #[serde(rename = "projectKey")]
    pub project_key: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Repository {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct PullRequest {
    pub number: u64,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Sender {
    pub name: Option<String>,
    #[serde(rename = "userId")]
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Notification {
    pub id: u64,
    #[serde(rename = "alreadyRead")]
    pub already_read: bool,
    pub reason: i32,
    pub project: Option<Project>,
    pub issue: Option<Issue>,
    pub comment: Option<Comment>,
    pub repository: Option<Repository>,
    #[serde(rename = "pullRequest")]
    pub pull_request: Option<PullRequest>,
    #[serde(rename = "pullRequestComment")]
    pub pull_request_comment: Option<Comment>,
    pub sender: Option<Sender>,
    pub created: Option<String>,
}

impl Notification {
    pub fn issue_key(&self) -> Option<&str> {
        self.issue
            .as_ref()
            .map(|issue| issue.issue_key.as_str())
            .filter(|key| !key.is_empty())
    }

    /// お知らせの対象を示す見出し。PR に課題が付いていても、お知らせの対象は PR。
    pub fn key(&self) -> Option<String> {
        match &self.pull_request {
            Some(pull_request) => Some(format!("PR #{}", pull_request.number)),
            None => self.issue_key().map(str::to_owned),
        }
    }

    pub fn comment_text(&self) -> Option<&str> {
        self.comment
            .as_ref()
            .or(self.pull_request_comment.as_ref())
            .and_then(|comment| comment.content.as_deref())
            .filter(|content| !content.is_empty())
    }

    /// 課題の担当者になっただけのお知らせか。担当者の変更と同時に書かれたコメントは、
    /// 別のお知らせにならずこのお知らせに入って届くので、コメントがあれば含めない。
    pub fn is_plain_assignment(&self) -> bool {
        self.reason == REASON_ASSIGNED && self.comment_text().is_none()
    }

    pub fn summary_text(&self) -> String {
        if let Some(pull_request) = &self.pull_request {
            return pull_request
                .summary
                .clone()
                .filter(|summary| !summary.is_empty())
                .or_else(|| self.key())
                .unwrap_or_default();
        }
        if let Some(issue) = &self.issue {
            if let Some(summary) = issue.summary.as_ref().filter(|s| !s.is_empty()) {
                return summary.clone();
            }
            if !issue.issue_key.is_empty() {
                return issue.issue_key.clone();
            }
        }
        if let Some(comment) = &self.comment {
            if let Some(content) = comment.content.as_ref().filter(|s| !s.is_empty()) {
                return content.chars().take(80).collect();
            }
        }
        format!("お知らせ #{}", self.id)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Myself {
    pub id: u64,
    #[serde(rename = "userId")]
    pub user_id: String,
    pub name: String,
}

const REASON_ASSIGNED: i32 = 1;

pub fn reason_label(reason: i32) -> &'static str {
    match reason {
        REASON_ASSIGNED => "担当者に設定",
        2 => "コメント",
        3 => "課題を追加",
        4 => "課題を更新",
        5 => "添付ファイルを追加",
        6 => "プロジェクトに追加",
        10 => "PRの担当者に設定",
        11 => "PRにコメント",
        12 => "PRを追加",
        13 => "PRを更新",
        _ => "お知らせ",
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NotificationItem {
    pub id: u64,
    pub already_read: bool,
    pub reason: i32,
    pub reason_label: String,
    pub summary: String,
    pub key: Option<String>,
    pub url: String,
    pub created: Option<String>,
    pub sender_name: Option<String>,
    pub body: Option<String>,
}

pub fn parse_notifications(body: &str) -> Result<Vec<Notification>, ApiError> {
    serde_json::from_str(body).map_err(|err| ApiError::Parse(err.to_string()))
}

pub fn parse_myself(body: &str) -> Result<Myself, ApiError> {
    serde_json::from_str(body).map_err(|err| ApiError::Parse(err.to_string()))
}

pub fn unread_only(notifications: Vec<Notification>) -> Vec<Notification> {
    notifications
        .into_iter()
        .filter(|item| !item.already_read)
        .collect()
}

/// お知らせ 100 件に長い課題の詳細が付いても収まる大きさにする。
const MAX_BODY_BYTES: usize = 32 * 1024 * 1024;

async fn read_body(mut response: Response) -> Result<String, ApiError> {
    let status = response.status();
    if !status.is_success() {
        return Err(ApiError::from_status(status.as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(ApiError::ResponseTooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[derive(Clone)]
pub struct BacklogClient {
    http: Client,
    api_base_override: Option<String>,
}

impl BacklogClient {
    pub fn new(api_base_override: Option<String>) -> Result<Self, ApiError> {
        let http = Client::builder()
            .user_agent("backbell/0.1")
            .timeout(std::time::Duration::from_secs(20))
            // 転送先は `BACKLOG_DOMAINS` で確かめていない。追うと URL の API キーが Referer で渡る。
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(ApiError::from)?;
        Ok(Self {
            http,
            api_base_override,
        })
    }

    fn endpoint(&self, host: &str, path: &str) -> Result<String, ApiError> {
        let origin = api_origin(host, self.api_base_override.as_deref())?;
        Ok(format!("{origin}{path}"))
    }

    pub async fn fetch_myself(&self, host: &str, api_key: &str) -> Result<Myself, ApiError> {
        if api_key.trim().is_empty() {
            return Err(ApiError::MissingApiKey);
        }
        let url = self.endpoint(host, "/api/v2/users/myself")?;
        let response = self
            .http
            .get(url)
            .query(&[("apiKey", api_key)])
            .send()
            .await?;
        parse_myself(&read_body(response).await?)
    }

    /// 新しい順に `count` 件まで返す。Backlog の上限は 100 件。
    pub async fn fetch_notifications(
        &self,
        host: &str,
        api_key: &str,
        count: u8,
    ) -> Result<Vec<Notification>, ApiError> {
        if api_key.trim().is_empty() {
            return Err(ApiError::MissingApiKey);
        }
        let url = self.endpoint(host, "/api/v2/notifications")?;
        let response = self
            .http
            .get(url)
            .query(&[("apiKey", api_key), ("count", &count.to_string())])
            .send()
            .await?;
        parse_notifications(&read_body(response).await?)
    }

    pub async fn mark_as_read(&self, host: &str, api_key: &str, id: u64) -> Result<(), ApiError> {
        if api_key.trim().is_empty() {
            return Err(ApiError::MissingApiKey);
        }
        let url = self.endpoint(host, &format!("/api/v2/notifications/{id}/markAsRead"))?;
        let status = self
            .http
            .post(url)
            .query(&[("apiKey", api_key)])
            .send()
            .await?
            .status();
        if !status.is_success() {
            return Err(ApiError::from_status(status.as_u16()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
    [
      {
        "id": 299,
        "alreadyRead": false,
        "reason": 2,
        "issue": { "id": 4531, "issueKey": "TEST2-17", "summary": "ログインできない" },
        "comment": { "id": 9876, "content": "再現しました" },
        "sender": { "name": "eguchi", "userId": "eguchi" },
        "created": "2013-10-31T06:58:59Z"
      },
      {
        "id": 300,
        "alreadyRead": true,
        "reason": 1,
        "issue": { "issueKey": "TEST2-18", "summary": "既読" }
      }
    ]
    "#;

    #[test]
    fn parses_notification_payload() {
        let items = parse_notifications(SAMPLE).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, 299);
        assert_eq!(items[0].issue_key(), Some("TEST2-17"));
        assert_eq!(items[0].summary_text(), "ログインできない");
        assert_eq!(items[0].comment.as_ref().and_then(|c| c.id), Some(9876));
        assert_eq!(reason_label(items[0].reason), "コメント");
        assert!(!items[0].already_read);
    }

    #[test]
    fn filters_unread_notifications() {
        let items = unread_only(parse_notifications(SAMPLE).unwrap());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, 299);
    }

    #[test]
    fn rejects_invalid_json() {
        let err = parse_notifications("{not-json").unwrap_err();
        assert!(matches!(err, ApiError::Parse(_)));
    }

    #[test]
    fn parses_myself() {
        let user = parse_myself(r#"{"id":1,"userId":"admin","name":"管理者"}"#).unwrap();
        assert_eq!(user.name, "管理者");
        assert_eq!(user.user_id, "admin");
    }
}
