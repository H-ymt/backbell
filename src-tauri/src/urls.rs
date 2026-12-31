use crate::backlog::Notification;
use crate::error::ApiError;
use url::Url;

/// API キーを送る先をここに限る。打ち間違えたホストや Backlog 以外へキーを渡さない。
const BACKLOG_DOMAINS: [&str; 3] = ["backlog.jp", "backlog.com", "backlogtool.com"];

fn is_backlog_space(host: &str) -> bool {
    host.split_once('.')
        .is_some_and(|(space, domain)| !space.is_empty() && BACKLOG_DOMAINS.contains(&domain))
}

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
    let host = parsed.host_str().ok_or(ApiError::InvalidHost)?.to_ascii_lowercase();
    if !is_backlog_space(&host) {
        return Err(ApiError::InvalidHost);
    }
    Ok(host)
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

/// `url` が `host` のスペースのページか。
pub fn is_in_space(host: &str, url: &str) -> bool {
    space_root_url(host).is_ok_and(|root| url.starts_with(&root))
}

pub fn issue_url(host: &str, issue_key: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    let key = issue_key.trim();
    if key.is_empty() {
        return space_root_url(&host);
    }
    Ok(format!("https://{host}/view/{key}"))
}

fn pull_request_url(
    host: &str,
    project_key: &str,
    repository: &str,
    number: u64,
) -> Result<String, ApiError> {
    let root = space_root_url(host)?;
    if project_key.is_empty() || repository.is_empty() {
        return Ok(root);
    }
    let mut url = Url::parse(&root).map_err(|_| ApiError::InvalidHost)?;
    url.path_segments_mut()
        .map_err(|()| ApiError::InvalidHost)?
        .extend(["git", project_key, repository, "pullRequests"])
        .push(&number.to_string());
    Ok(url.into())
}

pub fn api_key_settings_url(host: &str) -> Result<String, ApiError> {
    let host = normalize_host(host)?;
    Ok(format!("https://{host}/EditApiSettings.action"))
}

pub fn notification_target_url(host: &str, notification: &Notification) -> Result<String, ApiError> {
    if let Some(pull_request) = &notification.pull_request {
        return match (&notification.project, &notification.repository) {
            (Some(project), Some(repository)) => pull_request_url(
                host,
                &project.project_key,
                &repository.name,
                pull_request.number,
            ),
            _ => space_root_url(host),
        };
    }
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
    use crate::backlog::{Issue, Notification, Project, PullRequest};

    #[test]
    fn only_https_pages_of_the_same_space_are_in_space() {
        let host = "a.backlog.jp";
        assert!(is_in_space(host, "https://a.backlog.jp/view/PROJ-1#comment-2"));
        assert!(is_in_space(host, "https://a.backlog.jp/"));
        for url in [
            "https://b.backlog.jp/view/PROJ-1",
            "https://a.backlog.jp.example.com/view/PROJ-1",
            "https://a.backlog.jp@example.com/",
            "http://a.backlog.jp/view/PROJ-1",
            "file:///Applications/Calculator.app",
        ] {
            assert!(!is_in_space(host, url), "{url}");
        }
    }

    fn notification_with_issue(key: Option<&str>) -> Notification {
        Notification {
            id: 1,
            already_read: false,
            reason: 2,
            project: None,
            issue: key.map(|issue_key| Issue {
                issue_key: issue_key.to_string(),
                summary: Some("summary".into()),
            }),
            comment: None,
            repository: None,
            pull_request: None,
            pull_request_comment: None,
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
    fn pull_request_without_repository_opens_space_root() {
        let mut notification = notification_with_issue(Some("PROJ-9"));
        notification.project = Some(Project {
            project_key: "PROJ".into(),
        });
        notification.pull_request = Some(PullRequest {
            number: 9,
            summary: None,
        });
        let url = notification_target_url("example.backlog.jp", &notification).unwrap();
        assert_eq!(url, "https://example.backlog.jp/");
    }

    #[test]
    fn builds_api_key_settings_url() {
        assert_eq!(
            api_key_settings_url("https://Example.backlog.jp/dashboard").unwrap(),
            "https://example.backlog.jp/EditApiSettings.action"
        );
    }

    #[test]
    fn accepts_only_backlog_spaces() {
        for host in ["a.backlog.jp", "a.backlog.com", "a.backlogtool.com"] {
            assert_eq!(normalize_host(host).unwrap(), host);
        }
        for host in [
            "",
            "backlog.jp",
            "a.backlog.co",
            "a.notbacklog.jp",
            "a.backlog.jp.example.com",
            "a.backlog.jp@example.com",
        ] {
            assert!(normalize_host(host).is_err(), "{host}");
        }
    }

    #[test]
    fn normalizes_host_from_url() {
        assert_eq!(
            normalize_host("https://example.backlog.jp/dashboard").unwrap(),
            "example.backlog.jp"
        );
    }
}
