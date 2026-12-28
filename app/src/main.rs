//! «دفتر سرمایه ۲۰۲۷» — Persian RTL research dashboard.
//! Framework: Axum (see README for the evaluation and rationale).
//! All research data and frontend assets are embedded at compile time: one static binary, no runtime data files.

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use std::{collections::HashMap, net::SocketAddr, sync::Arc};

const INDEX_HTML: &str = include_str!("../assets/index.html");
const STYLES_CSS: &str = include_str!("../assets/styles.css");
const APP_JS: &str = include_str!("../assets/app.js");
const DASHBOARD_JSON: &str = include_str!("../../research/data/dashboard.json");

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Regular.woff2");
const FONT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Medium.woff2");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-SemiBold.woff2");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Bold.woff2");
const FONT_BLACK: &[u8] = include_bytes!("../assets/fonts/Vazirmatn-Black.woff2");

const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[derive(Clone)]
pub struct AppState {
    pub dashboard: Arc<Value>,
    pub summaries: Arc<Vec<Value>>,
    pub ideas: Arc<HashMap<String, Value>>,
}

fn asset_response(
    bytes: &'static [u8],
    content_type: &'static str,
    cache: &'static str,
) -> Response {
    let mut res = Response::new(Body::from(bytes));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    res
}

fn text_response(body: &'static str, content_type: &'static str) -> Response {
    let mut res = Response::new(Body::from(body));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    res
}

pub fn load_state() -> AppState {
    let dashboard: Value =
        serde_json::from_str(DASHBOARD_JSON).expect("dashboard.json is valid JSON");
    let ideas_arr = dashboard["ideas"].as_array().expect("ideas array").clone();
    let mut ideas = HashMap::new();
    let mut summaries = Vec::new();
    const SUMMARY_KEYS: &[&str] = &[
        "id",
        "rank",
        "title",
        "tagline",
        "category",
        "sector",
        "tier",
        "decision",
        "score",
        "weightedRaw",
        "scores",
        "repos",
        "businessModel",
        "audience",
        "wedge",
        "reason",
        "verdicts",
    ];
    for idea in ideas_arr {
        let id = idea["id"].as_str().expect("idea id").to_string();
        let mut s = serde_json::Map::new();
        for k in SUMMARY_KEYS {
            if let Some(v) = idea.get(*k) {
                s.insert((*k).to_string(), v.clone());
            }
        }
        summaries.push(Value::Object(s));
        ideas.insert(id, idea);
    }
    AppState {
        dashboard: Arc::new(dashboard),
        summaries: Arc::new(summaries),
        ideas: Arc::new(ideas),
    }
}

async fn index() -> Response {
    text_response(INDEX_HTML, "text/html; charset=utf-8")
}

async fn styles() -> Response {
    asset_response(
        STYLES_CSS.as_bytes(),
        "text/css; charset=utf-8",
        "public, max-age=3600",
    )
}

async fn app_js() -> Response {
    asset_response(
        APP_JS.as_bytes(),
        "text/javascript; charset=utf-8",
        "public, max-age=3600",
    )
}

async fn font_regular() -> Response {
    asset_response(
        FONT_REGULAR,
        "font/woff2",
        "public, max-age=31536000, immutable",
    )
}
async fn font_medium() -> Response {
    asset_response(
        FONT_MEDIUM,
        "font/woff2",
        "public, max-age=31536000, immutable",
    )
}
async fn font_semibold() -> Response {
    asset_response(
        FONT_SEMIBOLD,
        "font/woff2",
        "public, max-age=31536000, immutable",
    )
}
async fn font_bold() -> Response {
    asset_response(
        FONT_BOLD,
        "font/woff2",
        "public, max-age=31536000, immutable",
    )
}
async fn font_black() -> Response {
    asset_response(
        FONT_BLACK,
        "font/woff2",
        "public, max-age=31536000, immutable",
    )
}

async fn api_health(State(state): State<AppState>) -> Json<Value> {
    let d = &state.dashboard;
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "ideas": d["ideas"].as_array().map(|a| a.len()).unwrap_or(0),
        "top7": state.summaries.iter().filter(|i| i["tier"] == "top7").count(),
        "generated_at": d["meta"]["generated_at"],
    }))
}

async fn api_dashboard(State(state): State<AppState>) -> Response {
    let mut res = Json(state.dashboard.as_ref().clone()).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn api_ideas(State(state): State<AppState>) -> Response {
    let mut res = Json(Value::Array(state.summaries.as_ref().clone())).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn api_idea(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.ideas.get(&id) {
        Some(idea) => {
            let mut res = Json(idea.clone()).into_response();
            res.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            res
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"error": "idea_not_found", "id": id})),
        )
            .into_response(),
    }
}

async fn api_sources(State(state): State<AppState>) -> Response {
    let mut res = Json(state.dashboard["sources"].clone()).into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn api_not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(json!({"error": "not_found"}))).into_response()
}

pub fn build_app(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/assets/styles.css", get(styles))
        .route("/assets/app.js", get(app_js))
        .route("/assets/fonts/Vazirmatn-Regular.woff2", get(font_regular))
        .route("/assets/fonts/Vazirmatn-Medium.woff2", get(font_medium))
        .route("/assets/fonts/Vazirmatn-SemiBold.woff2", get(font_semibold))
        .route("/assets/fonts/Vazirmatn-Bold.woff2", get(font_bold))
        .route("/assets/fonts/Vazirmatn-Black.woff2", get(font_black))
        .route("/api/health", get(api_health))
        .route("/api/dashboard", get(api_dashboard))
        .route("/api/ideas", get(api_ideas))
        .route("/api/ideas/{id}", get(api_idea))
        .route("/api/sources", get(api_sources))
        .route("/api/{*rest}", get(api_not_found))
        .with_state(state)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(windows)]
    {
        let _ = ctrl_c.await;
    }
    #[cfg(not(windows))]
    {
        let terminate = async {
            if let Ok(mut sig) =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            {
                sig.recv().await;
            }
        };
        tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    }
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(4321);
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let addr: SocketAddr = format!("{host}:{port}").parse().expect("valid HOST/PORT");
    let app = build_app(load_state());
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind address");
    println!("«دفتر سرمایه ۲۰۲۷» on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::Request;
    use tower::ServiceExt;

    async fn get(app: &Router, uri: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let resp = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        (status, headers, bytes)
    }

    fn app() -> Router {
        build_app(load_state())
    }

    #[test]
    fn state_contains_validated_dataset() {
        let s = load_state();
        let ideas = s.dashboard["ideas"].as_array().unwrap();
        assert_eq!(ideas.len(), 26);
        let top7: Vec<_> = ideas.iter().filter(|i| i["tier"] == "top7").collect();
        assert_eq!(top7.len(), 7);
        // sorted descending by score
        for w in ideas.windows(2) {
            assert!(w[0]["weightedRaw"].as_f64().unwrap() >= w[1]["weightedRaw"].as_f64().unwrap());
        }
        // weights sum to 100
        let weights = s.dashboard["meta"]["weights"].as_object().unwrap();
        assert_eq!(
            weights.values().map(|v| v.as_u64().unwrap()).sum::<u64>(),
            100
        );
        for idea in ideas {
            let repos = idea["repos"].as_array().unwrap();
            assert!((2..=5).contains(&repos.len()), "{} repo count", idea["id"]);
            assert_eq!(idea["scores"].as_object().unwrap().len(), 10);
            if idea["tier"] == "top7" {
                let plan = idea["plan30"].as_array().unwrap();
                assert!(plan.iter().any(|p| p["week"] == 1) && plan.iter().any(|p| p["week"] == 4));
                assert_eq!(idea["scenarios"]["rows"].as_array().unwrap().len(), 3);
                assert!(!idea["architecture"]["dataFlow"]
                    .as_array()
                    .unwrap()
                    .is_empty());
                assert!(idea["sources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|src| s.dashboard["sources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|x| &x["id"] == src)));
            } else {
                assert_eq!(idea["verdicts"].as_object().unwrap().len(), 5);
            }
        }
        // top 7 must be the seven highest-scoring ideas (tiers are not hand-assigned)
        let cutoff = top7.last().unwrap()["weightedRaw"].as_f64().unwrap();
        for idea in ideas.iter().filter(|i| i["tier"] != "top7") {
            assert!(idea["weightedRaw"].as_f64().unwrap() <= cutoff);
        }
    }

    #[test]
    fn all_top7_have_every_required_section() {
        let s = load_state();
        for idea in s.dashboard["ideas"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["tier"] == "top7")
        {
            for key in [
                "concept",
                "audience",
                "problem",
                "gapDetail",
                "competitors",
                "architecture",
                "revenueModelDetail",
                "pricing",
                "scenarios",
                "mvp",
                "acquisition",
                "viralLoop",
                "risks",
                "plan30",
                "kpis",
                "repoNotes",
                "sources",
            ] {
                assert!(!idea[key].is_null(), "{} missing {key}", idea["id"]);
            }
            for repo in idea["repos"].as_array().unwrap() {
                assert!(repo["url"]
                    .as_str()
                    .unwrap()
                    .starts_with("https://github.com/"));
                assert!(repo["stars"].as_u64().unwrap() > 0);
                assert!(!repo["license"].as_str().unwrap().is_empty());
            }
        }
    }

    #[tokio::test]
    async fn index_is_persian_rtl_shell() {
        let (status, headers, body) = get(&app(), "/").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["content-type"], "text/html; charset=utf-8");
        assert!(headers.contains_key("content-security-policy"));
        let html = String::from_utf8(body).unwrap();
        assert!(html.contains("lang=\"fa\"") && html.contains("dir=\"rtl\""));
        assert!(html.contains("دفتر سرمایه ۲۰۲۷"));
        assert!(html.contains("/assets/app.js") && html.contains("/assets/styles.css"));
    }

    #[tokio::test]
    async fn static_assets_and_fonts_are_embedded() {
        let a = app();
        let (st, h, css) = get(&a, "/assets/styles.css").await;
        assert_eq!(st, StatusCode::OK);
        assert!(h["content-type"].to_str().unwrap().starts_with("text/css"));
        assert!(String::from_utf8(css).unwrap().contains("--lime"));
        let (st, h, js) = get(&a, "/assets/app.js").await;
        assert_eq!(st, StatusCode::OK);
        assert!(h["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/javascript"));
        assert!(String::from_utf8(js).unwrap().contains("/api/ideas"));
        let (st, h, font) = get(&a, "/assets/fonts/Vazirmatn-Bold.woff2").await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(h["content-type"], "font/woff2");
        assert_eq!(&font[..4], b"wOF2");
        assert!(font.len() > 40_000);
    }

    #[tokio::test]
    async fn api_health_and_dashboard() {
        let a = app();
        let (st, _, body) = get(&a, "/api/health").await;
        assert_eq!(st, StatusCode::OK);
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["ideas"], 26);
        assert_eq!(v["top7"], 7);

        let (st, h, body) = get(&a, "/api/dashboard").await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(h["cache-control"], "no-store");
        let d: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(d["ideas"].as_array().unwrap().len(), 26);
        assert_eq!(d["sources"].as_array().unwrap().len(), 42);
        assert_eq!(d["constraints"].as_array().unwrap().len(), 7);
        assert_eq!(d["ideas"][0]["id"], "meetmind");
        assert_eq!(d["meta"]["fx"]["usd_toman"], 287000);
    }

    #[tokio::test]
    async fn api_ideas_summary_and_detail() {
        let a = app();
        let (st, _, body) = get(&a, "/api/ideas").await;
        assert_eq!(st, StatusCode::OK);
        let list: Vec<Value> = serde_json::from_slice(&body).unwrap();
        assert_eq!(list.len(), 26);
        assert!(list[0].get("plan30").is_none());
        assert!(list[0]["scores"].is_object());

        let (st, _, body) = get(&a, "/api/ideas/meetmind").await;
        assert_eq!(st, StatusCode::OK);
        let idea: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(idea["tier"], "top7");
        assert_eq!(idea["plan30"].as_array().unwrap().len(), 4);
        assert_eq!(idea["repos"][0]["name"], "Meetily");

        let (st, _, body) = get(&a, "/api/ideas/voice_notes").await;
        assert_eq!(st, StatusCode::OK);
        let idea: Value = serde_json::from_slice(&body).unwrap();
        assert!(idea["scenarios"]["rows"].as_array().unwrap().len() == 3);

        let (st, _, body) = get(&a, "/api/ideas/does-not-exist").await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        let err: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(err["error"], "idea_not_found");
    }

    #[tokio::test]
    async fn api_sources_and_unknown_route() {
        let a = app();
        let (st, _, body) = get(&a, "/api/sources").await;
        assert_eq!(st, StatusCode::OK);
        let src: Vec<Value> = serde_json::from_slice(&body).unwrap();
        assert_eq!(src.len(), 42);
        assert!(src
            .iter()
            .any(|s| s["id"] == "S33" && s["url"].as_str().unwrap().contains("treasury.gov")));
        let (st, _, body) = get(&a, "/api/nope").await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["error"],
            "not_found"
        );
    }
}
