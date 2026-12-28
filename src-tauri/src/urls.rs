use crate::backlog::Notification;
use crate::error::ApiError;
use url::Url;

pub fn normalize_host(input: &str) -> Result<String, ApiError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ApiError::InvalidHost);
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let parsed = Url::parse(&candidate).map_err(|_| ApiError::InvalidHost)?;
    let host = parsed.host_str().ok_or(ApiError::InvalidHost)?;
    if host.is_empty() || host.contains(' ') {
        return Err(ApiError::InvalidHost);
    }
    Ok(host.to_ascii_lowercase())
}

pub fn api_origin(host: &str, override_base: Option<&str>) -> Result<String, ApiError> {
    if let Some(base) = override_base {
        let trimmed = base.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(ApiError::InvalidHost);
        }
        return Ok(trimmed.to_string());
    }
    let host = normalize_host(host)?;
    Ok(format!("https://{host}"))
}

pub fn space_root_url(host: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    Ok(format!("https://{host}/"))
}

pub fn issue_url(host: &str, issue_key: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    let key = issue_key.trim();
    if key.is_empty() {
        return space_root_url(&host);
    }
    Ok(format!("https://{host}/view/{key}"))
}

pub fn api_key_settings_url(host: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    Ok(format!("https://{host}/EditApiSettings.action"))
}

pub fn notification_target_url(host: &str, notification: &Notification) -> Result<String, ApiError> {
    match notification.issue_key() {
        Some(key) => {
            let base = issue_url(host, key)?;
            match notification.comment.as_ref().and_then(|c| c.id) {
                Some(comment_id) => Ok(format!("{base}#comment-{comment_id}")),
                None => Ok(base),
            }
        }
        None => space_root_url(host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backlog::{Issue, Notification};

    fn notification_with_issue(key: Option<&str>) -> Notification {
        Notification {
            id: 1,
            already_read: false,
            reason: 2,
            issue: key.map(|issue_key| Issue {
                issue_key: issue_key.to_string(),
                summary: Some("summary".into()),
            }),
            comment: None,
            sender: None,
            created: None,
        }
    }

    #[test]
    fn builds_issue_view_url() {
        let url = issue_url("example.backlog.jp", "PROJ-12").unwrap();
        assert_eq!(url, "https://example.backlog.jp/view/PROJ-12");
    }

    #[test]
    fn falls_back_to_space_root_without_issue() {
        let notification = notification_with_issue(None);
        let url = notification_target_url("example.backlog.jp", &notification).unwrap();
        assert_eq!(url, "https://example.backlog.jp/");
    }

    #[test]
    fn uses_issue_url_when_issue_key_exists() {
        let notification = notification_with_issue(Some("BLG-9"));
        let url = notification_target_url("https://Example.backlog.jp/", &notification).unwrap();
        assert_eq!(url, "https://example.backlog.jp/view/BLG-9");
    }

    #[test]
    fn appends_comment_anchor_when_comment_id_exists() {
        let mut notification = notification_with_issue(Some("BLG-9"));
        notification.comment = Some(crate::backlog::Comment {
            id: Some(12345),
            content: Some("確認しました".into()),
        });
        let url = notification_target_url("example.backlog.jp", &notification).unwrap();
        assert_eq!(url, "https://example.backlog.jp/view/BLG-9#comment-12345");
    }

    #[test]
    fn builds_api_key_settings_url() {
        assert_eq!(
            api_key_settings_url("https://Example.backlog.jp/dashboard").unwrap(),
            "https://example.backlog.jp/EditApiSettings.action"
        );
    }

    #[test]
    fn normalizes_host_from_url() {
        assert_eq!(
            normalize_host("https://example.backlog.jp/dashboard").unwrap(),
            "example.backlog.jp"
        );
    }
}
