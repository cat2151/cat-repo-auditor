use super::*;
use chrono::{Duration, Utc};

#[test]
fn relative_date_invalid_input_returns_as_is() {
    let result = relative_date("not-a-date");
    assert_eq!(result, "not-a-date");
}

#[test]
fn relative_date_old_timestamp_returns_years() {
    // 2000-01-01 is always many years in the past
    let result = relative_date("2000-01-01T00:00:00Z");
    assert!(result.ends_with('y'), "expected year format, got: {result}");
}

#[test]
fn fnv1a_is_deterministic() {
    assert_eq!(fnv1a("hello"), fnv1a("hello"));
    assert_ne!(fnv1a("hello"), fnv1a("world"));
}

#[test]
fn relative_date_today() {
    let ts = (Utc::now() - Duration::hours(1))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    assert_eq!(relative_date(&ts), "today");
}

#[test]
fn relative_date_days() {
    let ts = (Utc::now() - Duration::days(3))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let result = relative_date(&ts);
    assert!(result.ends_with('d'), "expected Nd format, got: {result}");
}

#[test]
fn relative_date_weeks() {
    let ts = (Utc::now() - Duration::weeks(2))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let result = relative_date(&ts);
    assert!(result.ends_with('w'), "expected Nw format, got: {result}");
}

#[test]
fn relative_date_months() {
    let ts = (Utc::now() - Duration::days(45))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let result = relative_date(&ts);
    assert!(result.ends_with("mo"), "expected Nmo format, got: {result}");
}

#[test]
fn format_date_iso_roundtrips_valid_date() {
    let iso = "2024-03-15T10:30:00Z";
    assert_eq!(format_date_iso(iso), "2024-03-15T10:30:00Z");
}

#[test]
fn format_date_iso_returns_input_on_invalid() {
    let bad = "not-a-date";
    assert_eq!(format_date_iso(bad), bad);
}

const VALID_PAGE: &str = r#"{"data":{"repositoryOwner":{"repositories":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}}},"rateLimit":{"remaining":1,"limit":5000,"resetAt":"2026-01-01T00:00:00Z"}}}"#;

#[test]
fn fetch_page_with_retry_recovers_after_gateway_error_and_truncated_json() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut responses = vec![
        Err(anyhow::anyhow!("gh command failed: HTTP 502")),
        Ok(String::from(r#"{"data":"#)),
        Ok(String::from(VALID_PAGE)),
    ]
    .into_iter();
    let Ok((output, _)) = fetch_page_with_retry(
        || responses.next().unwrap(),
        3,
        std::time::Duration::ZERO,
        &tx,
    ) else {
        panic!("expected success");
    };
    assert_eq!(output, VALID_PAGE);
    let progress: Vec<_> = rx.try_iter().collect();
    let logs: Vec<_> = progress
        .iter()
        .filter_map(|p| match p {
            FetchProgress::Log(msg) => Some(msg.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(logs.len(), 2);
    assert!(logs[0].contains("HTTP 502"), "{logs:?}");
    let retries: Vec<_> = progress
        .iter()
        .filter_map(|p| match p {
            FetchProgress::FetchRetry(msg) => Some(msg.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(retries.len(), 3, "two notices then a clear: {retries:?}");
    assert!(retries[0].as_deref().is_some_and(|m| m.contains("1/3")));
    assert!(retries[2].is_none());
}

#[test]
fn fetch_page_with_retry_gives_up_after_attempts_and_keeps_cause() {
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut calls = 0;
    let Err(err) = fetch_page_with_retry(
        || {
            calls += 1;
            Err(anyhow::anyhow!("gh command failed: HTTP 502"))
        },
        3,
        std::time::Duration::ZERO,
        &tx,
    ) else {
        panic!("expected error");
    };
    assert_eq!(calls, 3);
    let msg = format!("{err:#}");
    assert!(
        msg.contains("3 回失敗") && msg.contains("HTTP 502"),
        "{msg}"
    );
}
