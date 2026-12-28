use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::Path;

const MATCH_THRESHOLD: i64 = 45;
const MIN_STARS: i64 = 80;
const MAX_PUSHED_DAYS: i64 = 60;
const MAX_CREATED_DAYS: i64 = 540;

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
fn int(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_i64).unwrap_or(0)
}
fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}
fn read_json(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn read_or(path: &Path, fallback: Value) -> Result<Value, Box<dyn Error>> {
    if path.exists() {
        read_json(path)
    } else {
        Ok(fallback)
    }
}
fn write_json(path: &Path, value: &Value) -> Result<(), Box<dyn Error>> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

// Gregorian civil date to days since the Unix epoch.
fn day_number(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
fn date_days(s: &str) -> Option<i64> {
    let p: Vec<_> = s.get(..10)?.split('-').collect();
    if p.len() != 3 {
        return None;
    }
    let y: i64 = p[0].parse().ok()?;
    let m: i64 = p[1].parse().ok()?;
    let d: i64 = p[2].parse().ok()?;
    if !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if d > month_days[(m - 1) as usize] {
        return None;
    }
    Some(day_number(y, m, d))
}
fn utc_today() -> String {
    let days = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400) as i64;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}
fn age(s: &str, today: i64) -> Option<i64> {
    date_days(s).map(|d| today - d)
}
fn keyword_hit(haystack: &str, needle: &str) -> bool {
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.match_indices(&n).any(|(i, _)| {
        let before = h[..i].chars().next_back();
        let after = h[i + n.len()..].chars().next();
        let word = |c: Option<char>| c.is_some_and(|x| x.is_ascii_alphanumeric());
        !word(before) && !word(after)
    })
}
fn repo_text(repo: &Value) -> String {
    let mut parts = vec![
        text(repo, "full_name").to_owned(),
        text(repo, "description").to_owned(),
    ];
    parts.extend(
        arr(repo, "topics")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned),
    );
    parts.join(" ").to_ascii_lowercase()
}
fn stars_bonus(stars: i64) -> i64 {
    if stars >= 5000 {
        10
    } else if stars >= 1000 {
        8
    } else if stars >= 300 {
        5
    } else if stars >= 100 {
        2
    } else {
        0
    }
}
fn matches(repo: &Value, ideas: &[Value], rules: &Value, today: i64) -> Vec<Value> {
    let hay = repo_text(repo);
    let pushed = age(text(repo, "pushed_at"), today);
    let fresh = if pushed.is_some_and(|x| x <= 30) {
        4
    } else {
        0
    };
    let mut out = Vec::new();
    for idea in ideas {
        let id = text(idea, "id");
        let Some(words) = rules["IDEA_KEYWORDS"][id].as_array() else {
            continue;
        };
        let mut shared = Vec::new();
        let mut weight = 0i64;
        for pair in words {
            let Some(term) = pair.get(0).and_then(Value::as_str) else {
                continue;
            };
            if keyword_hit(&hay, term) {
                weight += pair.get(1).and_then(Value::as_i64).unwrap_or(0);
                shared.push(term.to_owned());
            }
        }
        if shared.is_empty() {
            continue;
        }
        let score = (15 * weight + stars_bonus(int(repo, "stars")) + fresh).min(100);
        out.push(
            json!({"idea_id": id, "idea_title": idea["title"], "score": score,
            "weight_sum": weight, "shared": shared.iter().take(8).cloned().collect::<Vec<_>>(),
            "repos_count": arr(idea, "repos").len()}),
        );
    }
    out.sort_by(|a, b| {
        int(b, "score")
            .cmp(&int(a, "score"))
            .then(int(b, "weight_sum").cmp(&int(a, "weight_sum")))
            .then(text(a, "idea_id").cmp(text(b, "idea_id")))
    });
    out
}
fn gate(repo: &Value, best: Option<&Value>, today: i64, permissive: &HashSet<String>) -> Value {
    let stars = int(repo, "stars");
    let created = age(text(repo, "created_at"), today);
    let pushed = age(text(repo, "pushed_at"), today);
    let license = text(repo, "license");
    let match_score = best.map(|m| int(m, "score")).unwrap_or(0);
    let checks = vec![
        json!({"key":"license","label":"مجوز روشن و تجاری","ok":permissive.contains(license),"detail":if permissive.contains(license) {format!("{license} — اجازه‌ی استفاده‌ی تجاری با نگه‌داشتن اعلان مجوز")} else {format!("مجوز «{}» برای ورود مستقیم به محصول تأیید نیست", if license.is_empty() {"نامشخص"} else {license})}}),
        json!({"key":"stars","label":format!("محبوبیت ≥ {MIN_STARS} ستاره"),"ok":stars >= MIN_STARS,"detail":format!("{} ستاره در لحظه‌ی خزش", grouped(stars))}),
        json!({"key":"active","label":format!("فعال در {MAX_PUSHED_DAYS} روز اخیر"),"ok":!repo["archived"].as_bool().unwrap_or(false) && pushed.is_some_and(|d| d <= MAX_PUSHED_DAYS),"detail":if repo["archived"].as_bool().unwrap_or(false) {"آرشیوشده".to_owned()} else if let Some(d)=pushed {format!("آخرین push: {d} روز پیش")} else {"تاریخ push نامشخص".to_owned()}}),
        json!({"key":"modern","label":format!("مدرن (ساخت ≤ {MAX_CREATED_DAYS} روز پیش)"),"ok":created.is_some_and(|d| d <= MAX_CREATED_DAYS),"detail":created.map(|d| format!("{d} روز از ساخت")).unwrap_or_else(|| "تاریخ ساخت نامشخص".to_owned())}),
        json!({"key":"match","label":format!("تطابق با یکی از ۲۶ ایده ≥ {MATCH_THRESHOLD}"),"ok":best.is_some() && match_score >= MATCH_THRESHOLD,"detail":best.map(|m| format!("بهترین تطابق: «{}» با امتیاز {match_score} از ۱۰۰", text(m,"idea_title"))).unwrap_or_else(|| "هیچ کلیدواژه‌ای با عنوان‌ها/مخازن ایده‌ها نخورد".to_owned())}),
    ];
    let passed = checks.iter().all(|c| c["ok"].as_bool() == Some(true));
    json!({"passed":passed,"checks":checks})
}
fn grouped(value: i64) -> String {
    let raw = value.to_string();
    let mut out = String::new();
    for (index, ch) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
fn compact(repo: &Value) -> Value {
    let full = text(repo, "full_name");
    json!({"full_name":full,"url":repo["url"],"name":if text(repo,"name").is_empty() {full.rsplit('/').next().unwrap_or("")} else {text(repo,"name")},
        "stars":repo["stars"],"license":repo["license"],"description":repo["description"],"topics":arr(repo,"topics").iter().take(6).cloned().collect::<Vec<_>>(),
        "created_at":repo["created_at"],"pushed_at":repo["pushed_at"]})
}
fn slug(url: &str) -> String {
    url.trim_end_matches('/')
        .split("github.com/")
        .last()
        .unwrap_or(url)
        .to_ascii_lowercase()
}

fn ingest_repo(item: &Value, source: &str) -> Option<Value> {
    let full = text(item, "full_name");
    if full.is_empty()
        || item["fork"].as_bool().unwrap_or(false)
        || item["archived"].as_bool().unwrap_or(false)
    {
        return None;
    }
    let url = if text(item, "html_url").is_empty() {
        format!("https://github.com/{full}")
    } else {
        text(item, "html_url").to_owned()
    };
    let lic = text(&item["license"], "spdx_id");
    Some(
        json!({"full_name":full,"url":url,"name":full.rsplit('/').next().unwrap_or(""),
        "stars":item["stargazers_count"].as_i64().unwrap_or(0),"forks":item["forks_count"].as_i64().unwrap_or(0),
        "license":if lic.is_empty() || lic=="NOASSERTION" {Value::Null} else {Value::String(lic.to_owned())},
        "description":item["description"].as_str().unwrap_or(""),"topics":item["topics"].as_array().cloned().unwrap_or_default(),
        "created_at":item["created_at"].as_str().unwrap_or(""),"pushed_at":item["pushed_at"].as_str().unwrap_or(""),
        "archived":false,"homepage":item["homepage"].as_str().unwrap_or(""),"sources":[source]}),
    )
}

pub fn build(data_dir: &Path, today: Option<&str>) -> Result<(), Box<dyn Error>> {
    let report = read_json(&data_dir.join("crawl_report.json"))?;
    let ideas_doc = read_json(&data_dir.join("ideas.json"))?;
    let ideas = ideas_doc.as_array().ok_or("ideas.json must be an array")?;
    let rules = read_json(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("radar_rules.json")
            .as_path(),
    )?;
    let today_s = today.map(str::to_owned).unwrap_or_else(utc_today);
    let today_n = date_days(&today_s).ok_or("today must be YYYY-MM-DD")?;
    let permissive: HashSet<String> = arr(&rules, "PERMISSIVE")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let mut queries = Vec::new();
    let mut radar: BTreeMap<String, Value> = BTreeMap::new();
    for source in arr(&report, "sources")
        .iter()
        .filter(|s| text(s, "name").starts_with("github_radar_"))
    {
        let name = text(source, "name");
        let label_scope = &rules["QUERY_LABELS"][name];
        let label = label_scope[0].as_str().unwrap_or(name);
        let scope = label_scope[1].as_str().unwrap_or("");
        let raw_rel = text(source, "raw_file");
        let raw = if !raw_rel.is_empty() && source["ok"].as_bool() == Some(true) {
            let data_root = data_dir.canonicalize()?;
            let raw_path = data_dir.join(raw_rel).canonicalize()?;
            if !raw_path.starts_with(&data_root) {
                return Err("crawl report raw_file escapes the data directory".into());
            }
            read_json(&raw_path)?
        } else {
            Value::Null
        };
        let items = arr(&raw, "items");
        for item in items {
            if let Some(repo) = ingest_repo(item, name) {
                let key = text(&repo, "full_name").to_ascii_lowercase();
                if let Some(existing) = radar.get_mut(&key) {
                    let mut sources: Vec<String> = arr(existing, "sources")
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect();
                    if !sources.iter().any(|s| s == name) {
                        sources.push(name.to_owned());
                    }
                    existing["sources"] = json!(sources);
                    if int(&repo, "stars") > int(existing, "stars") {
                        existing["stars"] = repo["stars"].clone();
                        existing["pushed_at"] = repo["pushed_at"].clone();
                    }
                } else {
                    radar.insert(key, repo);
                }
            }
        }
        queries.push(json!({"name":name,"label":label,"scope":scope,"query":source["query"].as_str().unwrap_or(""),"url":source["url"],
            "ok":source["ok"].as_bool().unwrap_or(false),"http_status":source["http_status"],
            "status":source["status"].as_str().unwrap_or(if source["ok"].as_bool()==Some(true) {"ok"} else {"failed"}),
            "total_count":raw["total_count"],"returned":items.len(),"fetched_at":source["fetched_at"]}));
    }
    if radar.is_empty() {
        return Err("all GitHub radar queries failed; previous radar.json kept".into());
    }

    let prior = read_or(
        &data_dir.join("radar_state.json"),
        json!({"repos":{},"history":[]}),
    )?;
    let mut seen = prior["repos"].as_object().cloned().unwrap_or_default();
    let mut new_today = Vec::new();
    let mut known = HashMap::new();
    for idea in ideas {
        for repo in arr(idea, "repos") {
            known.insert(
                slug(text(repo, "url")),
                (text(idea, "id").to_owned(), text(repo, "name").to_owned()),
            );
        }
    }
    for (key, repo) in &radar {
        if let Some(st) = seen.get_mut(key) {
            st["last_seen"] = json!(today_s);
            st["stars"] = repo["stars"].clone();
            st["license"] = repo["license"].clone();
            st["description"] = repo["description"].clone();
            st["created_at"] = repo["created_at"].clone();
        } else {
            new_today.push(text(repo, "full_name").to_owned());
            seen.insert(key.clone(),json!({"full_name":repo["full_name"],"url":repo["url"],"first_seen":today_s,"last_seen":today_s,"stars":repo["stars"],"stars_first":repo["stars"],"license":repo["license"],"description":repo["description"],"created_at":repo["created_at"]}));
        }
    }

    let mut repos: Vec<Value> = radar.values().cloned().collect();
    repos.sort_by(|a, b| {
        int(b, "stars")
            .cmp(&int(a, "stars"))
            .then(text(a, "full_name").cmp(text(b, "full_name")))
    });
    let catalog_repos = repos.clone();
    let mut candidates = Vec::new();
    let mut rejected = Vec::new();
    let mut unmatched_quality = Vec::new();
    let mut known_in_radar = Vec::new();
    for repo in repos {
        let repo_slug = slug(text(&repo, "url"));
        if let Some((idea_id, repo_name)) = known.get(&repo_slug) {
            known_in_radar.push(json!({"full_name":repo["full_name"],"url":repo["url"],"stars":repo["stars"],"license":repo["license"],"idea_id":idea_id,"repo_name":repo_name}));
            continue;
        }
        let all_matches = matches(&repo, ideas, &rules, today_n);
        let best = all_matches.first().cloned();
        let g = gate(&repo, best.as_ref(), today_n, &permissive);
        let created = age(text(&repo, "created_at"), today_n);
        let pushed = age(text(&repo, "pushed_at"), today_n);
        let mut item = compact(&repo);
        item["created_days"] = created.map_or(Value::Null, |d| json!(d));
        item["pushed_days"] = pushed.map_or(Value::Null, |d| json!(d));
        item["sources"] = repo["sources"].clone();
        item["matches"] = json!(all_matches.iter().take(3).cloned().collect::<Vec<_>>());
        item["match"] = best.clone().map_or(Value::Null, |v| v);
        item["gate"] = g.clone();
        item["kind"] = Value::Null;
        item["replace_repo"] = Value::Null;
        if let Some(m) = best.filter(|m| int(m, "score") >= MATCH_THRESHOLD) {
            let idea = ideas
                .iter()
                .find(|i| text(i, "id") == text(&m, "idea_id"))
                .ok_or("matched idea missing")?;
            if arr(idea, "repos").len() < 5 {
                item["kind"] = json!("add");
                item["reason"]=json!(format!("بین ۲ تا ۵ مخزن جای خالی دارد؛ «{}» با کلیدواژه‌های {} به «{}» می‌خورد و می‌تواند مخزن مکمل تازه باشد.",text(&repo,"full_name"),arr(&m,"shared").iter().filter_map(Value::as_str).collect::<Vec<_>>().join("، "),text(idea,"title")));
            } else {
                let weak = arr(idea, "repos")
                    .iter()
                    .min_by(|a, b| {
                        int(a, "stars")
                            .cmp(&int(b, "stars"))
                            .then(text(a, "name").cmp(text(b, "name")))
                    })
                    .ok_or("full idea has no repos")?;
                item["kind"] = json!("replace");
                item["replace_repo"] = json!({"name":weak["name"],"stars":weak["stars"],"url":weak["url"],"role":weak["role"]});
                item["reason"]=json!(format!("سبد این ایده پر است (۵ مخزن)؛ ضعیف‌ترین مخزن از نظر ستاره «{}» است. «{}» با {} پیشنهاد جایگزینی است؛ اول باید نقش و مجوزش مقایسه شود.",text(weak,"name"),text(&repo,"full_name"),arr(&m,"shared").iter().filter_map(Value::as_str).collect::<Vec<_>>().join("، ")));
            }
            item["decision"] = json!("pending");
            candidates.push(item.clone());
            if g["passed"] != true {
                rejected.push(item);
            }
        } else {
            item["decision"] = json!("none");
            item["reason"] =
                json!("هیچ تطابق کافی با ۲۶ ایده نداشت؛ فقط برای بذر ایده‌ی تازه بررسی می‌شود.");
            rejected.push(item);
            let non_match_ok = arr(&g, "checks")
                .iter()
                .filter(|c| text(c, "key") != "match")
                .all(|c| c["ok"] == true);
            if non_match_ok {
                unmatched_quality.push(repo);
            }
        }
    }

    let mut seeds = Vec::new();
    let themes = arr(&rules, "THEMES");
    for def in themes {
        let theme = text(def, "id");
        let label = text(def, "label");
        let words = arr(def, "words");
        let mut hits: Vec<(Value, Vec<String>)> = unmatched_quality
            .iter()
            .filter_map(|r| {
                let h = repo_text(r);
                let terms: Vec<String> = words
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|w| keyword_hit(&h, w))
                    .map(str::to_owned)
                    .collect();
                if terms.is_empty() {
                    None
                } else {
                    Some((r.clone(), terms))
                }
            })
            .collect();
        hits.sort_by(|a, b| {
            int(&b.0, "stars")
                .cmp(&int(&a.0, "stars"))
                .then(text(&a.0, "full_name").cmp(text(&b.0, "full_name")))
        });
        if hits.len() >= 2 {
            let mut shared: Vec<String> = hits[0]
                .1
                .iter()
                .filter(|w| hits[1].1.contains(w))
                .cloned()
                .collect();
            if shared.is_empty() {
                shared = hits[0]
                    .1
                    .iter()
                    .chain(hits[1].1.iter())
                    .take(4)
                    .cloned()
                    .collect();
                shared.sort();
                shared.dedup();
            }
            seeds.push(json!({"theme":theme,"label":label,"repos":[compact(&hits[0].0),compact(&hits[1].0)],"shared_terms":shared,"reason":format!("هر دو با تم «{label}» ({}) جورند و به هیچ‌کدام از ۲۶ ایده‌ی فعلی نچسبیدند؛ نامزد ساخت یک ایده‌ی تازه‌اند، نه امتیاز وزنی.", shared.join("، "))}));
        }
    }
    seeds.sort_by(|a, b| {
        let sa = arr(a, "repos").iter().map(|r| int(r, "stars")).sum::<i64>();
        let sb = arr(b, "repos").iter().map(|r| int(r, "stars")).sum::<i64>();
        sb.cmp(&sa)
    });
    seeds.truncate(3);

    let decisions = read_or(
        &data_dir.join("radar_decisions.json"),
        json!({"decisions":[]}),
    )?;
    let mut applied = Vec::new();
    let mut decision_errors = Vec::new();
    let mut approved = HashSet::new();
    for (index, dec) in arr(&decisions, "decisions").iter().enumerate() {
        if text(dec, "decision") != "approve" {
            continue;
        }
        let full = text(dec, "full_name").trim();
        let idx = candidates
            .iter()
            .position(|c| text(c, "full_name").eq_ignore_ascii_case(full));
        let Some(ci) = idx else {
            decision_errors.push(format!(
                "decision #{index}: «{full}» در نتایج رادار امروز نیست"
            ));
            continue;
        };
        let target = text(dec, "target_idea");
        let Some(idea) = ideas.iter().find(|i| text(i, "id") == target) else {
            decision_errors.push(format!("decision #{index}: ایده‌ی «{target}» وجود ندارد"));
            continue;
        };
        let kind = if text(dec, "kind").is_empty() {
            text(&candidates[ci], "kind").to_owned()
        } else {
            text(dec, "kind").to_owned()
        };
        let replace = text(dec, "replace_repo");
        if kind == "add" && arr(idea, "repos").len() >= 5 {
            decision_errors.push(format!(
                "decision #{index}: «{target}» پر است؛ برای افزودن باید یکی جایگزین شود"
            ));
            continue;
        }
        if kind == "replace"
            && (replace.is_empty()
                || !arr(idea, "repos")
                    .iter()
                    .any(|r| text(r, "name") == replace))
        {
            decision_errors.push(format!(
                "decision #{index}: مخزن جایگزین‌شونده «{replace}» در «{target}» نیست"
            ));
            continue;
        }
        if candidates[ci]["gate"]["passed"] != true {
            decision_errors.push(format!("decision #{index}: «{full}» از گیت رد نمی‌شود"));
            continue;
        }
        let key = full.to_ascii_lowercase();
        if !approved.insert(key) {
            decision_errors.push(format!("decision #{index}: تصمیم تکراری برای «{full}»"));
            continue;
        }
        candidates[ci]["decision"] = json!("approved");
        candidates[ci]["kind"] = json!(kind);
        if kind == "replace" {
            if let Some(r) = arr(idea, "repos")
                .iter()
                .find(|r| text(r, "name") == replace)
            {
                candidates[ci]["replace_repo"] =
                    json!({"name":r["name"],"stars":r["stars"],"url":r["url"],"role":r["role"]});
            }
        }
        applied.push(json!({"full_name":candidates[ci]["full_name"],"kind":kind,"target_idea":target,"replace_repo":if kind=="replace"{json!(replace)}else{Value::Null},
            "approved_at":if text(dec,"approved_at").is_empty(){json!(today_s)}else{dec["approved_at"].clone()},"note":dec["note"].as_str().unwrap_or(""),
            "repo":{"name":candidates[ci]["name"],"url":candidates[ci]["url"],"stars":candidates[ci]["stars"],"license":candidates[ci]["license"],"description":candidates[ci]["description"],"full_name":candidates[ci]["full_name"]},"reason":candidates[ci]["reason"]}));
    }

    let mut ranked: Vec<Value> = candidates
        .iter()
        .filter(|c| c["gate"]["passed"] == true && text(c, "decision") == "pending")
        .cloned()
        .collect();
    ranked.sort_by(|a, b| {
        int(&b["match"], "score")
            .cmp(&int(&a["match"], "score"))
            .then((text(a, "kind") != "add").cmp(&(text(b, "kind") != "add")))
            .then(
                int(b, "stars")
                    .cmp(&int(a, "stars"))
                    .then(text(a, "full_name").cmp(text(b, "full_name"))),
            )
    });
    let mut proposals = Vec::new();
    let mut per_idea: HashMap<String, usize> = HashMap::new();
    for c in ranked {
        let id = text(&c["match"], "idea_id").to_owned();
        let count = per_idea.entry(id).or_default();
        if *count >= 2 {
            continue;
        }
        *count += 1;
        proposals.push(c);
        if proposals.len() >= 8 {
            break;
        }
    }
    let mut gate_failed: Vec<Value> = rejected
        .iter()
        .filter(|c| !c["match"].is_null())
        .cloned()
        .collect();
    let gate_failed_count = gate_failed.len();
    gate_failed.sort_by(|a, b| {
        int(&b["match"], "score")
            .cmp(&int(&a["match"], "score"))
            .then(int(b, "stars").cmp(&int(a, "stars")))
    });
    let mut others: Vec<Value> = rejected
        .iter()
        .filter(|c| c["match"].is_null())
        .cloned()
        .collect();
    others.sort_by(|a, b| {
        int(b, "stars")
            .cmp(&int(a, "stars"))
            .then(text(a, "full_name").cmp(text(b, "full_name")))
    });
    let mut recent = Vec::new();
    for mut c in gate_failed {
        c["failed_labels"] = json!(arr(&c["gate"], "checks")
            .iter()
            .filter(|x| x["ok"] != true)
            .map(|x| x["label"].clone())
            .collect::<Vec<_>>());
        recent.push(c);
    }
    for mut c in others {
        let mut labels = vec![json!("تطابق کافی با ۲۶ ایده")];
        labels.extend(
            arr(&c["gate"], "checks")
                .iter()
                .filter(|x| x["ok"] != true)
                .map(|x| x["label"].clone()),
        );
        c["failed_labels"] = json!(labels);
        recent.push(c);
    }
    recent.truncate(8);

    let new_visible = new_today
        .iter()
        .filter(|n| !known.contains_key(&n.to_ascii_lowercase()))
        .count();
    let total_stars = radar.values().map(|r| int(r, "stars")).sum::<i64>();
    let history = prior["history"].as_array().cloned().unwrap_or_default();
    let mut history: Vec<Value> = history
        .into_iter()
        .filter(|h| text(h, "date") != today_s)
        .collect();
    history.push(json!({"date":today_s,"radar_repos":radar.len(),"new_to_portfolio":candidates.len(),"new_today":new_visible,"proposals":proposals.len(),"stars_total":total_stars}));
    if history.len() > 60 {
        history.drain(0..history.len() - 60);
    }
    let first_run = if text(&prior, "first_run").is_empty() {
        today_s.clone()
    } else {
        text(&prior, "first_run").to_owned()
    };
    let tracked = seen.len();
    let mut state_repos = Map::new();
    for (k, v) in seen {
        state_repos.insert(k, v);
    }
    let state = json!({"updated_at":today_s,"first_run":first_run,"repos":Value::Object(state_repos),"history":history});
    let license_unknown = radar
        .values()
        .filter(|r| !permissive.contains(text(r, "license")))
        .count();
    let catalog: Vec<Value> = catalog_repos
        .iter()
        .map(|r| {
            let key = slug(text(r, "url"));
            let description: String = text(r, "description").chars().take(160).collect();
            json!({"full_name":r["full_name"],"url":r["url"],"stars":r["stars"],"license":r["license"],
                "description":description,"created_at":r["created_at"],"pushed_at":r["pushed_at"],"sources":r["sources"],
                "in_portfolio":known.contains_key(&key)})
        })
        .collect();
    let state_history: Vec<Value> = history
        .iter()
        .rev()
        .take(14)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let state_view = json!({"first_run":state["first_run"],"updated_at":state["updated_at"],"history":state_history});
    let stats = json!({"radar_repos":radar.len(),"known_in_radar":known_in_radar.len(),"new_to_portfolio":candidates.len(),"new_today":new_visible,"proposals":proposals.len(),
        "add":proposals.iter().filter(|c|text(c,"kind")=="add").count(),"replace":proposals.iter().filter(|c|text(c,"kind")=="replace").count(),"seeds":seeds.len(),"tracked":tracked,
        "days_tracked":state["history"].as_array().map(Vec::len).unwrap_or(0),"applied":applied.len(),"gate_failed":gate_failed_count,
        "unmatched":rejected.iter().filter(|c|c["match"].is_null()).count(),"license_unknown":license_unknown});
    let mut licenses: Vec<String> = permissive.iter().cloned().collect();
    licenses.sort();
    let policy = json!({"match_threshold":MATCH_THRESHOLD,"min_stars":MIN_STARS,"max_pushed_days":MAX_PUSHED_DAYS,
        "max_created_days":MAX_CREATED_DAYS,"permissive_licenses":licenses,"max_repos_per_idea":5});
    let radar_out = json!({"generated_at":today_s,"policy":policy,
        "queries":queries,"stats":stats,"proposals":proposals,"recent":recent,"seeds":seeds,"known_in_radar":known_in_radar,"catalog":catalog,
        "applied":applied,"decision_errors":decision_errors,"state":state_view,"method":"فراداده عمومی GitHub (ستاره، مجوز، تاریخ، توضیح) → تطابق کلیدواژه‌ای با ایده‌ها → گیت ساخت سریع؛ امتیاز تطابق با امتیاز ایده هم‌مقیاس نیست و این سیگنال‌ها اثبات تقاضا یا درآمد نیستند."});
    write_json(&data_dir.join("radar_state.json"), &state)?;
    write_json(
        &data_dir.join("radar_applied.json"),
        &json!({"generated_at":today_s,"applied":applied,"errors":decision_errors}),
    )?;
    write_json(&data_dir.join("radar.json"), &radar_out)?;
    println!(
        "radar: {} repositories | {} proposals | {} seeds | {} approvals",
        radar.len(),
        radar_out["proposals"].as_array().map(Vec::len).unwrap_or(0),
        radar_out["seeds"].as_array().map(Vec::len).unwrap_or(0),
        radar_out["applied"].as_array().map(Vec::len).unwrap_or(0)
    );
    Ok(())
}
