//! Polite live-signal crawler (Rust + reqwest + scraper).
//!
//! - Checks robots.txt per host and honours Disallow rules for `User-agent: *`.
//! - Sends an identifiable User-Agent, serialises requests with a delay.
//! - Hashes every response (SHA-256) and writes a machine-readable audit report.
//! - Never fabricates data: blocked/failed sources are recorded as failures.

use regex::Regex;
use scraper::{Html, Selector};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::time::sleep;

const UA: &str = "Iran2027ResearchBot/0.1 (+solo-research; polite; contact: local-dev)";
const DELAY: Duration = Duration::from_millis(1200);

const SOURCES: &[(&str, &str, &str)] = &[
    (
        "rustyard_apps",
        "https://rustyard.store/api/v1/apps.json",
        "json",
    ),
    (
        "github_trending_daily",
        "https://github.com/trending",
        "html",
    ),
    // GitHub robots.txt disallows `/*?since=*`; kept here deliberately so the report records the skip.
    (
        "github_trending_rust_weekly",
        "https://github.com/trending/rust?since=weekly",
        "html",
    ),
    (
        "hn_show_hn",
        "https://hn.algolia.com/api/v1/search_by_date?tags=show_hn&hitsPerPage=50",
        "json",
    ),
    (
        "producthunt_feed",
        "https://www.producthunt.com/feed",
        "atom",
    ),
    (
        "indiehackers_feed",
        "https://www.indiehackers.com/feed.xml",
        "atom",
    ),
];

#[derive(Default)]
struct Robots {
    rules: Vec<(bool, String)>, // (allow, path-prefix)
}

impl Robots {
    fn parse(txt: &str) -> Self {
        let mut active = false;
        let mut rules = Vec::new();
        for raw in txt.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (k, v) = match line.split_once(':') {
                Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim()),
                None => continue,
            };
            match k.as_str() {
                "user-agent" => active = v == "*",
                "allow" if active => rules.push((true, v.to_string())),
                "disallow" if active && !v.is_empty() => rules.push((false, v.to_string())),
                _ => {}
            }
        }
        Robots { rules }
    }
    fn allowed(&self, path_and_query: &str) -> bool {
        let mut best: Option<(usize, bool)> = None;
        for (allow, pat) in &self.rules {
            if pattern_matches(pat, path_and_query) {
                let len = pat.len();
                if best.map(|(l, _)| len > l).unwrap_or(true) {
                    best = Some((len, *allow));
                }
            }
        }
        best.map(|(_, allow)| allow).unwrap_or(true)
    }
}

fn pattern_matches(pattern: &str, path: &str) -> bool {
    // Simple robots wildcard matcher supporting * and trailing $.
    let anchored_end = pattern.ends_with('$');
    let pat = pattern.trim_end_matches('$');
    let mut p = path;
    let parts: Vec<&str> = pat.split('*').collect();
    if !p.starts_with(parts[0]) {
        return false;
    }
    p = &p[parts[0].len()..];
    for part in &parts[1..] {
        match p.find(part) {
            Some(i) => p = &p[i + part.len()..],
            None => return false,
        }
    }
    if anchored_end {
        p.is_empty()
    } else {
        true
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    // Howard Hinnant's civil_from_days: days since 1970-01-01 -> (year, month, day).
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    (y, mo as u32, d as u32)
}

fn now_iso() -> String {
    // 2026-12-26T00:00:00Z style using UNIX epoch conversion (UTC).
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (y, mo, d) = civil_from_days(days);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn days_ago_ymd(days: u64) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let d = (secs / 86400) as i64 - days as i64;
    let (y, mo, day) = civil_from_days(d);
    format!("{y:04}-{mo:02}-{day:02}")
}

async fn robots_allowed(
    client: &reqwest::Client,
    url: &reqwest::Url,
    cache: &mut HashMap<String, Robots>,
) -> bool {
    let host = match url.host_str() {
        Some(h) => h.to_string(),
        None => return false,
    };
    let scheme = url.scheme();
    if !cache.contains_key(&host) {
        let robots_url = format!("{scheme}://{host}/robots.txt");
        let parsed = match client.get(&robots_url).send().await {
            Ok(r) if r.status().is_success() => Robots::parse(&r.text().await.unwrap_or_default()),
            _ => Robots::default(), // 404 or unreachable robots => no published rules
        };
        cache.insert(host.clone(), parsed);
    }
    let path = match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_string(),
    };
    cache.get(&host).map(|r| r.allowed(&path)).unwrap_or(true)
}

async fn fetch_source(
    client: &reqwest::Client,
    dir: &Path,
    name: &str,
    url: &str,
    parser: &str,
    robots: &mut HashMap<String, Robots>,
) -> Value {
    let parsed_url = match reqwest::Url::parse(url) {
        Ok(u) => u,
        Err(e) => return json!({"name": name, "url": url, "ok": false, "error": e.to_string()}),
    };
    if !robots_allowed(client, &parsed_url, robots).await {
        return json!({"name": name, "url": url, "ok": false, "status": "robots_disallowed"});
    }
    let started = Instant::now();
    // GitHub REST API: JSON media type, pinned API version and optional token (raises rate limit).
    let mut request = client.get(url);
    if name.starts_with("github_radar") {
        request = request
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            if !token.trim().is_empty() {
                request = request.bearer_auth(token.trim());
            }
        }
    }
    let resp = request.send().await;
    let elapsed_ms = started.elapsed().as_millis();
    match resp {
        Ok(r) => {
            let status = r.status();
            let bytes = r.bytes().await.unwrap_or_default();
            let hash = sha256_hex(&bytes);
            let ext = match parser {
                "json" | "github" => "json",
                "html" => "html",
                _ => "xml",
            };
            let raw_path = dir.join("live").join(format!("{name}.{ext}"));
            if status.is_success() {
                if let Some(parent) = raw_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&raw_path, &bytes);
            }
            let text = String::from_utf8_lossy(&bytes);
            let parsed = if status.is_success() {
                match parser {
                    "json" | "github" => parse_json(name, &text, dir),
                    "html" => parse_trending(&text),
                    _ => parse_feed(&text),
                }
            } else {
                json!({"error": format!("http_{}", status.as_u16())})
            };
            json!({
                "name": name, "url": url, "ok": status.is_success(),
                "http_status": status.as_u16(), "bytes": bytes.len(), "sha256": hash,
                "fetched_at": now_iso(), "elapsed_ms": elapsed_ms,
                "raw_file": if status.is_success() { Some(raw_path.strip_prefix(dir).unwrap_or(&raw_path).to_string_lossy().replace('\\', "/")) } else { None },
                "parsed": parsed
            })
        }
        Err(e) => {
            json!({"name": name, "url": url, "ok": false, "error": e.to_string(), "elapsed_ms": elapsed_ms})
        }
    }
}

fn parse_json(name: &str, text: &str, dir: &Path) -> Value {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return json!({"error": e.to_string()}),
    };
    match name {
        "rustyard_apps" => {
            let items = v["items"].as_array().cloned().unwrap_or_default();
            let mut licenses: HashMap<String, usize> = HashMap::new();
            let mut cats: HashMap<String, usize> = HashMap::new();
            let mut keywords: HashMap<String, usize> = HashMap::new();
            for a in &items {
                let lic = a["license"].as_str().unwrap_or("none").to_string();
                *licenses.entry(lic).or_default() += 1;
                let c = a["category"]
                    .as_str()
                    .unwrap_or("uncategorised")
                    .to_string();
                *cats.entry(c).or_default() += 1;
                if let Some(kws) = a["keywords"].as_array() {
                    for k in kws {
                        if let Some(s) = k.as_str() {
                            *keywords.entry(s.to_lowercase()).or_default() += 1;
                        }
                    }
                }
            }
            let top = |m: &HashMap<String, usize>, n: usize| {
                let mut x: Vec<_> = m.iter().map(|(k, v)| (k.clone(), *v)).collect();
                x.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                x.into_iter()
                    .take(n)
                    .map(|(k, v)| json!({"key": k, "count": v}))
                    .collect::<Vec<_>>()
            };
            let mut s: Vec<(String, u64)> = items
                .iter()
                .map(|a| {
                    (
                        a["name"].as_str().unwrap_or("?").to_string(),
                        a["stars"].as_u64().unwrap_or(0),
                    )
                })
                .collect();
            s.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let top_stars: Vec<Value> = s
                .into_iter()
                .take(10)
                .map(|(n, st)| json!({"name": n, "stars": st}))
                .collect();
            let summary = json!({
                "generated_at": v["generated_at"], "apps": items.len(),
                "top_licenses": top(&licenses, 10), "top_categories": top(&cats, 12),
                "categories_total": cats.len(), "feature_keywords_total": keywords.len(),
                "verified_build": items.iter().filter(|a| a["verified_build"].as_bool() == Some(true)).count(),
                "rust_only_or_mostly": items.iter().filter(|a| a["rust_percent"].as_u64().unwrap_or(0) >= 80).count(),
                "top_stars": top_stars
            });
            let _ = std::fs::write(
                dir.join("rustyard_summary.json"),
                serde_json::to_string_pretty(&summary).unwrap_or_default(),
            );
            summary
        }
        _ if name.starts_with("github_radar_") => {
            // GitHub /search/repositories payload; keep only auditable fields for the radar pipeline.
            let items = v["items"].as_array().cloned().unwrap_or_default();
            let repos: Vec<Value> = items.iter().map(|r| {
                json!({
                    "full_name": r["full_name"], "url": r["html_url"], "description": r["description"],
                    "stars": r["stargazers_count"], "forks": r["forks_count"], "language": r["language"],
                    "license": r["license"]["spdx_id"], "topics": r["topics"],
                    "created_at": r["created_at"], "pushed_at": r["pushed_at"],
                    "archived": r["archived"], "fork": r["fork"], "homepage": r["homepage"],
                    "open_issues": r["open_issues_count"]
                })
            }).collect();
            let mut out =
                json!({"total_count": v["total_count"], "count": repos.len(), "repos": repos});
            if !v["message"].is_null() {
                out["message"] = v["message"].clone();
            }
            out
        }
        _ => json!({"keys": v.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>())}),
    }
}

fn parse_trending(html: &str) -> Value {
    let doc = Html::parse_document(html);
    let article_sel = Selector::parse("article.Box-row").unwrap();
    let link_sel = Selector::parse("h2 a").unwrap();
    let desc_sel = Selector::parse("p").unwrap();
    let stars_sel = Selector::parse("a[href$='/stargazers']").unwrap();
    let mut repos = Vec::new();
    for art in doc.select(&article_sel) {
        let Some(link) = art.select(&link_sel).next() else {
            continue;
        };
        let href = link
            .value()
            .attr("href")
            .unwrap_or("")
            .trim_matches('/')
            .to_string();
        let name = link
            .text()
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let desc = art
            .select(&desc_sel)
            .next()
            .map(|p| p.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .unwrap_or_default();
        let stars = art
            .select(&stars_sel)
            .next()
            .map(|a| a.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .unwrap_or_default();
        if !href.is_empty() {
            repos.push(
                json!({"repo": href, "name": name, "description": desc, "stars_text": stars}),
            );
        }
    }
    json!({"count": repos.len(), "repos": repos})
}

fn parse_feed(xml: &str) -> Value {
    let entry_re = Regex::new(r"(?is)<(?:entry|item)\b[^>]*>(.*?)</(?:entry|item)>").unwrap();
    let title_re = Regex::new(r"(?s)<title[^>]*>(.*?)</title>").unwrap();
    let link_re = Regex::new(r#"(?s)<link[^>]*href="([^"]+)"[^>]*/?>"#).unwrap();
    let link_text_re = Regex::new(r"(?is)<link[^>]*>(.*?)</link>").unwrap();
    let date_re = Regex::new(
        r"(?is)<(?:published|updated|pubDate)[^>]*>(.*?)</(?:published|updated|pubDate)>",
    )
    .unwrap();
    let description_re =
        Regex::new(r"(?is)<(?:description|summary)[^>]*>(.*?)</(?:description|summary)>").unwrap();
    let mut entries = Vec::new();
    for cap in entry_re.captures_iter(xml) {
        let body = &cap[1];
        let decode = |value: &str| {
            value
                .trim()
                .replace("<![CDATA[", "")
                .replace("]]>", "")
                .replace("&amp;", "&")
                .replace("&quot;", "\"")
                .replace("&#39;", "'")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
        };
        let title = title_re
            .captures(body)
            .map(|c| decode(&c[1]))
            .unwrap_or_default();
        let link = link_re
            .captures(body)
            .map(|c| c[1].to_string())
            .or_else(|| link_text_re.captures(body).map(|c| decode(&c[1])))
            .unwrap_or_default();
        let date = date_re
            .captures(body)
            .map(|c| decode(&c[1]))
            .unwrap_or_default();
        let summary = description_re
            .captures(body)
            .map(|c| decode(&c[1]))
            .unwrap_or_default();
        if !title.is_empty() && !link.is_empty() {
            entries.push(json!({"title": title, "url": link, "date": date, "summary": summary}));
        }
    }
    json!({"count": entries.len(), "entries": entries.into_iter().take(40).collect::<Vec<_>>()})
}

#[tokio::main]
async fn main() {
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crawler crate has a workspace parent")
        .join("research")
        .join("data");
    let _ = std::fs::create_dir_all(out_dir.join("live"));
    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(30))
        .build()
        .expect("http client");
    let mut robots: HashMap<String, Robots> = HashMap::new();
    let mut report = Vec::new();
    let started = now_iso();
    for (name, url, parser) in SOURCES {
        eprintln!("→ fetching {name} ({url})");
        let item = fetch_source(&client, &out_dir, name, url, parser, &mut robots).await;
        eprintln!(
            "  ok={} status={}",
            item["ok"],
            item.get("http_status")
                .or_else(|| item.get("status"))
                .unwrap_or(&Value::Null)
        );
        report.push(item);
        sleep(DELAY).await;
    }
    // Daily GitHub radar: search repositories (famous, modern, newly created, useful topics).
    // Dates are computed at run time so the window always looks back from "today".
    let (d30, d45, d180) = (days_ago_ymd(30), days_ago_ymd(45), days_ago_ymd(180));
    let radar_queries: Vec<(&str, String)> = vec![
        (
            "github_radar_rising",
            format!("language:Rust stars:>=60 created:>{d30}"),
        ),
        (
            "github_radar_modern",
            format!("language:Rust stars:>=300 created:>{d180}"),
        ),
        (
            "github_radar_ai",
            format!("language:Rust topic:ai stars:>=150 pushed:>{d45}"),
        ),
        (
            "github_radar_cli",
            format!("language:Rust topic:cli stars:>=200 pushed:>{d45}"),
        ),
    ];
    let github_auth = std::env::var("GITHUB_TOKEN")
        .map(|t| !t.trim().is_empty())
        .unwrap_or(false);
    for (name, query) in &radar_queries {
        let url = reqwest::Url::parse_with_params(
            "https://api.github.com/search/repositories",
            &[
                ("q", query.as_str()),
                ("sort", "stars"),
                ("order", "desc"),
                ("per_page", "30"),
            ],
        )
        .map(|u| u.to_string())
        .unwrap_or_default();
        eprintln!("→ fetching {name} ({url})");
        let mut item = fetch_source(&client, &out_dir, name, &url, "github", &mut robots).await;
        item["query"] = json!(query);
        item["auth"] = json!(if github_auth { "token" } else { "anonymous" });
        eprintln!(
            "  ok={} status={} parsed={}",
            item["ok"],
            item.get("http_status")
                .or_else(|| item.get("status"))
                .unwrap_or(&Value::Null),
            item["parsed"]["count"]
        );
        report.push(item);
        sleep(DELAY).await;
    }
    let doc = json!({
        "crawler": "iran2027-crawler 0.2.0 (Rust, reqwest + scraper; GitHub radar)",
        "user_agent": UA, "delay_ms": DELAY.as_millis(), "started_at": started, "finished_at": now_iso(),
        "robots_aware": true,
        "github_auth": if github_auth { "token" } else { "anonymous" },
        "sources": report,
    });
    let report_path = out_dir.join("crawl_report.json");
    std::fs::write(&report_path, serde_json::to_string_pretty(&doc).unwrap())
        .expect("write report");
    println!("wrote {}", report_path.display());
}
