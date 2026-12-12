//! 轻量级 Prometheus 指标
//!
//! 设计取舍：不引入 `metrics` / `prometheus` 等依赖，仅用原子计数器 + 手写
//! 文本格式，与项目「单二进制、低依赖」的定位一致。
//!
//! 暴露的指标刻意保持「聚合且无敏感信息」——不含路径、用户、IP，
//! 因此可以安全地放在反向代理之后供 Prometheus 抓取。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use axum::extract::{Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::{Arc, LazyLock};
use sysinfo::System;

use crate::state::AppState;

/// 进程启动时刻，用于计算进程运行时长
static PROCESS_STARTED_AT: LazyLock<Instant> = LazyLock::new(Instant::now);

static REQUESTS_TOTAL: AtomicU64 = AtomicU64::new(0);
static RESPONSES_2XX: AtomicU64 = AtomicU64::new(0);
static RESPONSES_4XX: AtomicU64 = AtomicU64::new(0);
static RESPONSES_5XX: AtomicU64 = AtomicU64::new(0);

/// 记录一个进入的请求（由中间件调用）
pub fn record_request() {
    REQUESTS_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// 按状态码区间记录一个响应（由中间件调用）
pub fn record_response(status: u16) {
    let counter = match status {
        200..=299 => &RESPONSES_2XX,
        400..=499 => &RESPONSES_4XX,
        500..=599 => &RESPONSES_5XX,
        _ => return,
    };
    counter.fetch_add(1, Ordering::Relaxed);
}

/// 中间件：统计请求与响应数量
pub async fn track_metrics(request: Request, next: Next) -> Response {
    record_request();
    let response = next.run(request).await;
    record_response(response.status().as_u16());
    response
}

/// `GET /metrics` — Prometheus 文本格式
pub async fn metrics_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let body = render(&state).await;
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
}

/// 渲染全部指标
pub async fn render(state: &AppState) -> String {
    let mut out = String::with_capacity(1024);
    append_http_metrics(&mut out);
    append_process_metrics(&mut out, state).await;
    out
}

fn append_http_metrics(out: &mut String) {
    use std::fmt::Write;
    push_metric(
        out,
        "colophon_http_requests_total",
        "counter",
        "收到的 HTTP 请求总数",
    );
    let _ = writeln!(
        out,
        "colophon_http_requests_total {}",
        REQUESTS_TOTAL.load(Ordering::Relaxed)
    );

    push_metric(
        out,
        "colophon_http_responses_total",
        "counter",
        "按状态码分类的响应总数",
    );
    for (label, counter) in [
        ("2xx", &RESPONSES_2XX),
        ("4xx", &RESPONSES_4XX),
        ("5xx", &RESPONSES_5XX),
    ] {
        let _ = writeln!(
            out,
            "colophon_http_responses_total{{status=\"{label}\"}} {}",
            counter.load(Ordering::Relaxed)
        );
    }
}

async fn append_process_metrics(out: &mut String, state: &AppState) {
    use std::fmt::Write;
    let uptime_seconds = PROCESS_STARTED_AT.elapsed().as_secs();

    push_metric(
        out,
        "colophon_uptime_seconds",
        "gauge",
        "进程运行时长（秒）",
    );
    let _ = writeln!(out, "colophon_uptime_seconds {uptime_seconds}");

    push_metric(
        out,
        "colophon_process_resident_memory_bytes",
        "gauge",
        "进程常驻内存占用（字节）",
    );
    let rss = resident_memory_bytes().await;
    let _ = writeln!(out, "colophon_process_resident_memory_bytes {rss}");

    push_metric(
        out,
        "colophon_database_size_bytes",
        "gauge",
        "SQLite 数据库文件大小（字节）",
    );
    let db_bytes = database_size_bytes(state).await;
    let _ = writeln!(out, "colophon_database_size_bytes {db_bytes}");
}

/// 单个指标的三行头部（HELP + TYPE + 前缀说明）
fn push_metric(out: &mut String, name: &str, kind: &str, help: &str) {
    use std::fmt::Write;
    let _ = writeln!(out, "# HELP {name} {help}");
    let _ = writeln!(out, "# TYPE {name} {kind}");
}

async fn resident_memory_bytes() -> u64 {
    process_sample().await.map_or(0, |(rss, _)| rss)
}

pub(crate) async fn process_sample() -> Option<(u64, u64)> {
    tokio::task::spawn_blocking(|| {
        let mut system = System::new();
        let pid = sysinfo::Pid::from_u32(std::process::id());
        system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        system.process(pid).map(|p| (p.memory(), p.run_time()))
    })
    .await
    .unwrap_or_default()
}

async fn database_size_bytes(state: &AppState) -> u64 {
    tokio::fs::metadata(&state.db_path)
        .await
        .map_or(0, |meta| meta.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_metrics_include_expected_names() {
        let mut out = String::new();
        append_http_metrics(&mut out);
        assert!(out.contains("colophon_http_requests_total"));
        assert!(out.contains("colophon_http_responses_total{status=\"2xx\"}"));
        assert!(out.contains("colophon_http_responses_total{status=\"4xx\"}"));
        assert!(out.contains("colophon_http_responses_total{status=\"5xx\"}"));
    }

    #[test]
    fn metrics_have_help_and_type_lines() {
        let mut out = String::new();
        append_http_metrics(&mut out);
        assert!(out.contains("# HELP colophon_http_requests_total"));
        assert!(out.contains("# TYPE colophon_http_requests_total counter"));
    }

    #[test]
    fn record_response_classifies_status_ranges() {
        let before_2xx = RESPONSES_2XX.load(Ordering::Relaxed);
        record_response(204);
        assert_eq!(RESPONSES_2XX.load(Ordering::Relaxed), before_2xx + 1);

        let before_5xx = RESPONSES_5XX.load(Ordering::Relaxed);
        record_response(503);
        assert_eq!(RESPONSES_5XX.load(Ordering::Relaxed), before_5xx + 1);
    }

    #[test]
    fn record_response_ignores_unclassified_status() {
        // 3xx 不在统计范围内，不应改变任何计数器
        let before = RESPONSES_2XX.load(Ordering::Relaxed)
            + RESPONSES_4XX.load(Ordering::Relaxed)
            + RESPONSES_5XX.load(Ordering::Relaxed);
        record_response(302);
        let after = RESPONSES_2XX.load(Ordering::Relaxed)
            + RESPONSES_4XX.load(Ordering::Relaxed)
            + RESPONSES_5XX.load(Ordering::Relaxed);
        assert_eq!(before, after);
    }

    #[tokio::test]
    async fn resident_memory_is_non_zero() {
        // 进程自身内存必然大于 0
        assert!(resident_memory_bytes().await > 0);
    }
}
