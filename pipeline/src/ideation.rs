use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Duration;

const WEIGHTS: [(&str, f64); 10] = [
    ("revenue", 15.0),
    ("demand", 12.0),
    ("speed", 12.0),
    ("feasibility", 12.0),
    ("competition", 10.0),
    ("defensibility", 10.0),
    ("recurring", 10.0),
    ("virality", 8.0),
    ("devcost", 7.0),
    ("novelty", 4.0),
];

fn read(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn write(path: &Path, value: &Value) -> Result<(), Box<dyn Error>> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn unavailable(reason: &str) -> Value {
    json!({"status":"needs_configuration","generated_at":utc_date(),"threshold":9.5,
        "reason":reason,"candidates":[],"promotion":"هیچ ایده‌ای بدون عبور از آستانه و شواهد تقاضا جایگزین نمی‌شود."})
}

fn utc_date() -> String {
    let days = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400) as i64;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}")
}

fn url_set(sources: &Value) -> HashSet<String> {
    sources
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s["url"].as_str())
        .map(str::to_owned)
        .collect()
}

fn prompt(radar: &Value, content: &Value, sources: &Value) -> Value {
    let portfolio: Vec<Value> = content["ideas"].as_array().into_iter().flatten()
        .filter(|i| i["tier"] == "top7" || i["tier"] == "shortlist")
        .map(|i| json!({"title":i["title"],"score":i["score"],"category":i["category"],"problem":i["problem"].as_array().and_then(|a|a.first()).cloned().unwrap_or(Value::Null)}))
        .collect();
    let mut seeds: Vec<Value> = radar["seeds"].as_array().cloned().unwrap_or_default();
    seeds.truncate(8);
    let evidence: Vec<Value> = sources.as_array().into_iter().flatten()
        .filter(|s| s["kind"] != "داده" && s["url"].as_str().is_some_and(|u| !u.contains("github.com/") && !u.contains("rustyard.store/")))
        .take(20).map(|s| json!({"id":s["id"],"title":s["title"],"claim":s["claim"],"url":s["url"],"retrieved":s["retrieved"]})).collect();
    json!({"portfolio":portfolio,"repo_pair_seeds":seeds,"market_evidence":evidence})
}

fn score(candidate: &Value) -> Option<f64> {
    let mut total = 0.0;
    for (key, weight) in WEIGHTS {
        let value = candidate["scores"][key].as_f64()?;
        if !(0.0..=10.0).contains(&value) {
            return None;
        }
        total += value * weight;
    }
    Some(((total / 100.0) * 10.0).round() / 10.0)
}

fn review(
    mut candidate: Value,
    allowed_urls: &HashSet<String>,
    allowed_repos: &HashSet<String>,
) -> Value {
    let value = score(&candidate);
    let evidence = candidate["demand_evidence"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let valid: HashSet<String> = evidence
        .iter()
        .filter_map(|e| e["url"].as_str())
        .filter(|url| {
            allowed_urls.contains(*url)
                && !url.contains("github.com/")
                && !url.contains("rustyard.store/")
        })
        .map(str::to_owned)
        .collect();
    let repo_urls = candidate["repo_urls"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let repos_valid = (2..=5).contains(&repo_urls.len())
        && repo_urls
            .iter()
            .all(|u| u.as_str().is_some_and(|url| allowed_repos.contains(url)));
    let scores = &candidate["scores"];
    let build_gate = scores["speed"].as_f64().is_some_and(|v| v >= 6.0)
        && scores["feasibility"].as_f64().is_some_and(|v| v >= 7.0)
        && scores["devcost"].as_f64().is_some_and(|v| v >= 6.0)
        && candidate["mvp_weeks"].as_u64().is_some_and(|v| v <= 8);
    let passed = value.is_some_and(|v| v >= 9.5) && valid.len() >= 2 && repos_valid && build_gate;
    candidate["weighted_score_100"] = value.map_or(Value::Null, |v| json!(v * 10.0));
    candidate["score_out_of_10"] = value.map_or(Value::Null, |v| json!(v));
    candidate["qualified"] = json!(passed);
    candidate["decision"] = json!(if passed {
        "از آستانه‌ی امتیاز، شواهد تقاضا و گیت ساخت عبور کرد؛ واجد شرایط ارتقا است."
    } else {
        "فعلاً حفظ شود: امتیاز ۹۵، دو شاهد تقاضا، مخازن معتبر و گیت ساخت باید هم‌زمان تأیید شوند."
    });
    candidate
}

pub fn run(data_dir: &Path, content_path: &Path) -> Result<(), Box<dyn Error>> {
    let output_path = data_dir.join("ai_ideas.json");
    let key = env::var("IDEA_API_KEY").unwrap_or_default();
    let endpoint = env::var("IDEA_API_URL").unwrap_or_default();
    let model = env::var("IDEA_MODEL").unwrap_or_default();
    if key.is_empty() || endpoint.is_empty() || model.is_empty() {
        let result = unavailable("برای فعال‌کردن داوری روزانه، IDEA_API_KEY، IDEA_API_URL و IDEA_MODEL را به‌عنوان GitHub Secrets/Variables تنظیم کنید.");
        write(&output_path, &result)?;
        println!("ideation: skipped (model credentials/configuration missing)");
        return Ok(());
    }
    let radar = read(&data_dir.join("radar.json"))?;
    let content = read(content_path)?;
    let sources = read(&data_dir.join("sources.json"))?;
    let allowed_urls = url_set(&sources);
    let input = prompt(&radar, &content, &sources);
    let allowed_repos: HashSet<String> = input["repo_pair_seeds"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|seed| seed["repos"].as_array().into_iter().flatten())
        .filter_map(|repo| repo["url"].as_str())
        .map(str::to_owned)
        .collect();
    let system = "تو هیئت داوری پنج‌نقشی محصول برای بازار ایران هستی: بنیان‌گذار، خریدار شکاک، مهندس، رشد، سرمایه‌گذار. فقط از ورودی استفاده کن؛ منبع، repo یا تقاضا نساز. حداکثر ۳ ایده‌ی فارسی ساده و کم‌هزینه از ترکیب مخازن مکمل بساز. هر نقش یک ایراد مشخص و یک آزمون ارزان بده. برای هر ایده ۱۰ نمره صحیح ۰ تا ۱۰ با کلیدهای revenue,demand,speed,feasibility,competition,defensibility,recurring,virality,devcost,novelty بده. حداقل ۲ و حداکثر ۵ repo_urls دقیقاً از ورودی، mvp_weeks صحیح، و demand_evidence با URL دقیق از market_evidence بده؛ اگر شاهد نداری آرایه را خالی بگذار. JSON خالص با قالب {\"candidates\":[{\"title\":\"\",\"customer\":\"\",\"problem\":\"\",\"offer\":\"\",\"mvp\":\"\",\"mvp_weeks\":0,\"price_toman\":\"\",\"repo_urls\":[],\"scores\":{},\"demand_evidence\":[{\"claim\":\"\",\"url\":\"\"}],\"debate\":{\"founder\":\"\",\"buyer\":\"\",\"engineer\":\"\",\"growth\":\"\",\"investor\":\"\"},\"unknowns\":[]}]}";
    let client = Client::builder().timeout(Duration::from_secs(50)).build()?;
    let parsed = client.post(endpoint).bearer_auth(key).json(&json!({
        "model":model,"temperature":0.2,"max_tokens":1800,
        "messages":[{"role":"system","content":system},{"role":"user","content":input.to_string()}]
    })).send().and_then(|r| r.error_for_status()).and_then(|r| r.json::<Value>());
    let parsed = match parsed {
        Ok(response) => response,
        Err(_) => {
            let result = unavailable("درخواست مدل ناموفق بود؛ خزش روزانه بدون توقف ادامه یافت. پیکربندی endpoint و دسترسی مدل را بررسی کنید.");
            write(&output_path, &result)?;
            println!("ideation: model unavailable; daily crawl continues");
            return Ok(());
        }
    };
    let Some(raw) = parsed["choices"][0]["message"]["content"].as_str() else {
        let result =
            unavailable("پاسخ مدل قالب مورد انتظار را نداشت؛ خزش روزانه بدون توقف ادامه یافت.");
        write(&output_path, &result)?;
        return Ok(());
    };
    let parsed: Value = match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(_) => {
            let result = unavailable("پاسخ مدل JSON معتبر نبود؛ خزش روزانه بدون توقف ادامه یافت.");
            write(&output_path, &result)?;
            return Ok(());
        }
    };
    let candidates: Vec<Value> = parsed["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .take(3)
        .cloned()
        .map(|candidate| review(candidate, &allowed_urls, &allowed_repos))
        .collect();
    let qualified = candidates.iter().filter(|c| c["qualified"] == true).count();
    let result = json!({"status":"reviewed","generated_at":utc_date(),"threshold":9.5,
        "model":model,"call_count":1,"input_seed_count":input["repo_pair_seeds"].as_array().map_or(0,Vec::len),
        "qualified_count":qualified,"candidates":candidates,
        "policy":"امتیاز وزنی در Rust محاسبه می‌شود؛ نمره‌ی مدل به‌تنهایی کافی نیست. ارتقا فقط با نمره ≥ ۹۵ از ۱۰۰ و دو شاهد تقاضای غیر-GitHub از منابع خزیده‌شده ممکن است."});
    write(&output_path, &result)?;
    println!(
        "ideation: {} candidates | {} passed evidence threshold | 1 model call",
        result["candidates"].as_array().map_or(0, Vec::len),
        qualified
    );
    Ok(())
}
