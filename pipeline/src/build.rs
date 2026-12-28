use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::Path;

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
fn num(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}
fn decimal(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_i64().map(|n| n as f64))
        .unwrap_or(0.0)
}
fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn gate(idea: &Value, full: bool) -> Value {
    let scores = &idea["scores"];
    let repos = arr(&idea["repos"]);
    let mut checks = vec![
        json!({"key":"devcost","label":"سبکی ساخت ≥ ۶ از ۱۰","ok":num(&scores["devcost"])>=6,"detail":format!("سبکی ساخت {} از ۱۰ (حداقل ۶)",num(&scores["devcost"]))}),
        json!({"key":"feasibility","label":"اجراپذیری ≥ ۷ از ۱۰","ok":num(&scores["feasibility"])>=7,"detail":format!("اجراپذیری {} از ۱۰ (حداقل ۷)",num(&scores["feasibility"]))}),
        json!({"key":"speed","label":"سرعت درآمد ≥ ۶ از ۱۰","ok":num(&scores["speed"])>=6,"detail":format!("سرعت رسیدن به اولین درآمد {} از ۱۰ (حداقل ۶)",num(&scores["speed"]))}),
        json!({"key":"repos","label":"۲ تا ۵ مخزن آماده","ok":(2..=5).contains(&repos.len()),"detail":format!("{} مخزن در ترکیب",repos.len())}),
    ];
    if full {
        let weeks = idea["mvp"]["weeks"].as_i64();
        checks.push(json!({"key":"weeks","label":"MVP حداکثر ۸ هفته","ok":weeks.is_some_and(|w|w<=8),
            "detail":weeks.map(|w|format!("{w} هفته تا اولین نسخه‌ی قابل فروش")).unwrap_or_else(||"طول MVP ثبت نشده".to_owned())}));
    }
    json!({"passed":checks.iter().all(|c|c["ok"]==true),"checks":checks,"full":full})
}

fn score(idea: &Value, weights: &Value) -> Result<f64, Box<dyn Error>> {
    let values = idea["scores"]
        .as_object()
        .ok_or("idea scores must be an object")?;
    let weight_map = weights
        .as_object()
        .ok_or("meta.weights must be an object")?;
    if values.len() != weight_map.len() {
        return Err(format!("{} score/weight key count mismatch", s(idea, "id")).into());
    }
    let mut total = 0f64;
    for (key, weight) in weight_map {
        let value = values
            .get(key)
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("{} missing integer score `{key}`", s(idea, "id")))?;
        if !(1..=10).contains(&value) {
            return Err(format!("{} score `{key}` out of range", s(idea, "id")).into());
        }
        total += value as f64 * num(weight) as f64;
    }
    Ok(round2(total / 10.0))
}

fn apply_approved(
    ideas: &mut [Value],
    radar: &Value,
    applied_doc: &Value,
    permissive: &HashSet<String>,
) -> Result<(), Box<dyn Error>> {
    let catalog: HashMap<String, &Value> = arr(&radar["catalog"])
        .iter()
        .map(|r| (s(r, "url").trim_end_matches('/').to_ascii_lowercase(), r))
        .collect();
    for approval in arr(&applied_doc["applied"]) {
        let idea_id = s(approval, "target_idea");
        let idea = ideas
            .iter_mut()
            .find(|i| s(i, "id") == idea_id)
            .ok_or_else(|| format!("radar approval targets unknown idea `{idea_id}`"))?;
        let repo = &approval["repo"];
        let url = s(repo, "url").trim_end_matches('/').to_ascii_lowercase();
        let record = catalog.get(&url).ok_or_else(|| {
            format!(
                "approved repo missing from current radar: {}",
                s(repo, "url")
            )
        })?;
        if num(&record["stars"]) != num(&repo["stars"])
            || s(record, "license") != s(repo, "license")
        {
            return Err(format!("approved repo metadata drift: {}", s(repo, "name")).into());
        }
        if !permissive.contains(s(repo, "license")) {
            return Err(format!(
                "approved repo license is not permissive: {}",
                s(repo, "license")
            )
            .into());
        }
        let kind = s(approval, "kind");
        let mut entry = json!({"name":repo["name"],"url":repo["url"],"stars":repo["stars"],"license":repo["license"],"role":"مخزن مکمل تأییدشده از رادار GitHub","source":"radar","why":if s(approval,"note").is_empty(){"تأیید انسانی در radar_decisions.json"}else{s(approval,"note")}});
        let repos = idea["repos"]
            .as_array_mut()
            .ok_or("idea repos must be an array")?;
        if kind == "add" {
            if repos
                .iter()
                .any(|r| s(r, "url").eq_ignore_ascii_case(s(repo, "url")))
            {
                return Err(format!("radar add duplicates repo in idea {idea_id}").into());
            }
            if repos.len() >= 5 {
                return Err(format!("radar add overflows idea {idea_id}").into());
            }
            repos.push(entry);
        } else if kind == "replace" {
            let old = s(approval, "replace_repo");
            let idx = repos
                .iter()
                .position(|r| s(r, "name") == old)
                .ok_or_else(|| format!("radar replace target `{old}` missing in `{idea_id}`"))?;
            entry["replaces"] = json!(old);
            repos[idx] = entry;
        } else {
            return Err(format!("unknown approved radar kind `{kind}`").into());
        }
        if !idea["radarApplied"].is_array() {
            idea["radarApplied"] = json!([]);
        }
        idea["radarApplied"].as_array_mut().unwrap().push(json!({"date":approval["approved_at"],"kind":kind,"repo":repo["name"],"url":repo["url"],"replaces":approval["replace_repo"],"note":approval["note"]}));
    }
    Ok(())
}

fn output_json(path: &Path, value: &Value) -> Result<(), Box<dyn Error>> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn keep_current(ai_path: &Path, review: &mut Value, reason: &str) -> Result<bool, Box<dyn Error>> {
    review["promoted"] = json!(false);
    review["promotion_reason"] = json!(reason);
    output_json(ai_path, review)?;
    Ok(false)
}

fn promote_ai_candidate(
    content: &mut Value,
    data_dir: &Path,
    content_path: &Path,
) -> Result<bool, Box<dyn Error>> {
    let ai_path = data_dir.join("ai_ideas.json");
    if !ai_path.is_file() {
        return Ok(false);
    }
    let mut review: Value = serde_json::from_slice(&fs::read(&ai_path)?)?;
    if review["promotion_blocked"] == true {
        return Ok(false);
    }
    let Some(candidate) = arr(&review["candidates"])
        .iter()
        .find(|c| c["qualified"] == true)
        .cloned()
    else {
        return Ok(false);
    };
    let mut idea = candidate["idea"].clone();
    let new_id = s(&idea, "id").to_owned();
    if new_id.is_empty()
        || content["ideas"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|i| s(i, "id") == new_id)
    {
        return Ok(false);
    }
    let weights = &content["meta"]["weights"];
    let weighted = score(&idea, weights)?;
    if weighted < 95.0 {
        return keep_current(
            &ai_path,
            &mut review,
            "امتیاز باز‌محاسبه‌شده در Rust کمتر از ۹۵ است.",
        );
    }

    let data_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rules: Value = serde_json::from_slice(&fs::read(data_root.join("radar_rules.json"))?)?;
    let permissive: HashSet<String> = arr(&rules["PERMISSIVE"])
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let radar: Value = serde_json::from_slice(&fs::read(data_dir.join("radar.json"))?)?;
    let catalog: HashMap<String, &Value> = arr(&radar["catalog"])
        .iter()
        .map(|r| (s(r, "url").trim_end_matches('/').to_ascii_lowercase(), r))
        .collect();
    let mut repos = Vec::new();
    let selected_urls: HashSet<String> = arr(&candidate["repo_urls"])
        .iter()
        .filter_map(Value::as_str)
        .map(|url| url.trim_end_matches('/').to_ascii_lowercase())
        .collect();
    let mut role_urls = HashSet::new();
    for role in arr(&candidate["repo_roles"]) {
        let url = s(role, "url").trim_end_matches('/').to_ascii_lowercase();
        if !selected_urls.contains(&url) || !role_urls.insert(url.clone()) {
            return keep_current(
                &ai_path,
                &mut review,
                "نقش‌های مخازن با فهرست دقیق repoهای امتیازگرفته‌شده جور نیست.",
            );
        }
        let Some(record) = catalog.get(&url) else {
            return keep_current(
                &ai_path,
                &mut review,
                "یکی از مخازن نامزد در رادار امروز پیدا نشد.",
            );
        };
        if !permissive.contains(s(record, "license")) {
            return keep_current(
                &ai_path,
                &mut review,
                "مجوز یکی از مخازن برای استفاده‌ی تجاری روشن و مجاز نیست.",
            );
        }
        let name = s(record, "name");
        repos.push(json!({"name":name,"url":record["url"],"stars":record["stars"],"license":record["license"],
            "role":role["role"],"why":role["why"],"source":"ai-ideation"}));
    }
    if !(2..=5).contains(&repos.len()) || role_urls != selected_urls {
        return keep_current(
            &ai_path,
            &mut review,
            "ترکیب نهایی باید ۲ تا ۵ مخزن معتبر داشته باشد.",
        );
    }
    idea["repos"] = json!(repos);
    idea["repoNotes"] = json!(repos
        .iter()
        .map(|r| json!({
            "name":r["name"],"note":format!("{}؛ {}",s(r,"role"),s(r,"why"))
        }))
        .collect::<Vec<_>>());
    idea["scores"] = candidate["scores"].clone();
    idea["weightedRaw"] = json!(weighted);
    idea["tier"] = json!("top7");
    idea["sources"] = candidate["idea"]["sources"].clone();
    let source_ids: HashSet<String> = arr(&content["sources"])
        .iter()
        .map(|v| s(v, "id").to_owned())
        .collect();
    let source_urls: HashMap<String, String> = arr(&content["sources"])
        .iter()
        .map(|v| (s(v, "id").to_owned(), s(v, "url").to_owned()))
        .collect();
    if arr(&idea["sources"]).len() < 2
        || arr(&idea["sources"])
            .iter()
            .any(|v| !source_ids.contains(v.as_str().unwrap_or("")))
    {
        return keep_current(
            &ai_path,
            &mut review,
            "دو منبع تقاضای ثبت‌شده برای پرونده‌ی کامل تأیید نشد.",
        );
    }
    for competitor in arr(&idea["competitors"]) {
        let source_id = s(competitor, "source");
        let Some(source_url) = source_urls.get(source_id) else {
            return keep_current(
                &ai_path,
                &mut review,
                "شاهد رقیب به منبع ثبت‌شده‌ی معتبر وصل نیست.",
            );
        };
        if !s(competitor, "url").is_empty() && s(competitor, "url") != source_url {
            return keep_current(
                &ai_path,
                &mut review,
                "URL رقیب با URL منبع ثبت‌شده تطبیق ندارد.",
            );
        }
    }
    let required = [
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
        "sources",
    ];
    if required.iter().any(|key| idea[*key].is_null()) || arr(&idea["scenarios"]["rows"]).len() != 3
    {
        return keep_current(
            &ai_path,
            &mut review,
            "پرونده‌ی ایده یا سه سناریوی مالی کامل نیست.",
        );
    }
    let full_gate = gate(&idea, true);
    if full_gate["passed"] != true {
        return keep_current(
            &ai_path,
            &mut review,
            "گیت ساخت Rust راستی‌آزمایی نهایی را نپذیرفت.",
        );
    }
    idea["gate"] = full_gate;

    let ids: Vec<Value> = arr(&content["top7_ids"]).to_vec();
    if ids.len() != 7 {
        return Err("top7_ids must contain seven ideas before promotion".into());
    }
    let current_ideas = arr(&content["ideas"]);
    let mut weakest: Option<(&Value, f64)> = None;
    for id in ids.iter().filter_map(Value::as_str) {
        let Some(existing) = current_ideas.iter().find(|i| s(i, "id") == id) else {
            return Err(format!("top7 idea `{id}` missing during promotion").into());
        };
        let current_score = score(existing, weights)?;
        if weakest.is_none_or(|(_, score)| current_score < score) {
            weakest = Some((existing, current_score));
        }
    }
    let (replaced, replaced_score) = weakest.ok_or("top7 list is empty")?;
    if weighted <= replaced_score {
        review["promoted"] = json!(false);
        review["promotion_reason"] = json!(format!(
            "نمره‌ی {weighted} از ضعیف‌ترین برنده‌ی فعلی ({replaced_score}) بالاتر نیست."
        ));
        output_json(&ai_path, &review)?;
        return Ok(false);
    }
    let old_id = s(replaced, "id").to_owned();
    let old_snapshot = replaced.clone();
    let date = s(&review, "generated_at").to_owned();
    let history_path = data_dir.join("ai_promotion_history.json");
    let mut history: Value = if history_path.is_file() {
        serde_json::from_slice(&fs::read(&history_path)?)?
    } else {
        json!({"version":1,"events":[]})
    };
    let event_id = format!("{date}:{new_id}");
    history["events"]
        .as_array_mut()
        .ok_or("promotion history events must be an array")?
        .push(json!({
            "event_id":event_id,"date":date,"promoted_id":new_id,"replaced_id":old_id,
            "new_score":weighted,"replaced_score":replaced_score,"reverted_at":Value::Null,
            "replaced_snapshot":old_snapshot,"promoted_snapshot":idea.clone()
        }));
    content["ideas"]
        .as_array_mut()
        .ok_or("content ideas must be an array")?
        .push(idea);
    let mut top_ids: Vec<Value> = ids.iter().cloned().collect();
    if let Some(slot) = top_ids.iter_mut().find(|id| id.as_str() == Some(&old_id)) {
        *slot = json!(new_id);
    }
    content["top7_ids"] = json!(top_ids);
    output_json(&history_path, &history)?;
    output_json(content_path, content)?;
    review["promoted"] = json!(true);
    review["replaced_id"] = json!(old_id);
    review["promotion_event"] = json!(event_id);
    output_json(&ai_path, &review)?;
    println!(
        "ideation: promoted {new_id} ({weighted}/100), replaced {old_id} ({replaced_score}/100)"
    );
    Ok(true)
}

pub fn build(data_dir: &Path, content_path: &Path) -> Result<(), Box<dyn Error>> {
    let mut content: Value = serde_json::from_slice(&fs::read(content_path)?)?;
    promote_ai_candidate(&mut content, data_dir, content_path)?;
    let mut ideas = content["ideas"]
        .as_array()
        .cloned()
        .ok_or("content ideas must be an array")?;
    if ideas.len() < 20 {
        return Err("idea catalog must contain at least 20 ideas".into());
    }
    let weights = &content["meta"]["weights"];
    if weights
        .as_object()
        .ok_or("weights must be an object")?
        .values()
        .map(num)
        .sum::<i64>()
        != 100
    {
        return Err("idea weights must sum to 100".into());
    }
    let mut ids = HashSet::new();
    let source_ids: HashSet<String> = arr(&content["sources"])
        .iter()
        .map(|source| s(source, "id").to_owned())
        .collect();
    for idea in &mut ideas {
        let id = s(idea, "id").to_owned();
        if id.is_empty() || !ids.insert(id.clone()) {
            return Err(format!("missing or duplicate idea id `{id}`").into());
        }
        idea["weightedRaw"] = json!(score(idea, weights)?);
        idea["gate"] = gate(idea, false);
    }
    let applied_path = data_dir.join("radar_applied.json");
    let radar_path = data_dir.join("radar.json");
    let applied_doc: Value = if applied_path.exists() {
        serde_json::from_slice(&fs::read(&applied_path)?)?
    } else {
        json!({"applied":[],"errors":[]})
    };
    let radar: Value = if radar_path.exists() {
        serde_json::from_slice(&fs::read(&radar_path)?)?
    } else {
        Value::Null
    };
    if arr(&applied_doc["applied"]).len() > 0 && radar.is_null() {
        return Err("radar approvals exist but radar.json is missing".into());
    }
    let rules_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("radar_rules.json");
    let rules: Value = serde_json::from_slice(&fs::read(rules_path)?)?;
    let permissive: HashSet<String> = arr(&rules["PERMISSIVE"])
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    if !radar.is_null() {
        apply_approved(&mut ideas, &radar, &applied_doc, &permissive)?;
    }
    ideas.sort_by(|a, b| {
        decimal(&b["weightedRaw"])
            .total_cmp(&decimal(&a["weightedRaw"]))
            .then(s(a, "id").cmp(s(b, "id")))
    });

    let top7_source: HashSet<String> = arr(&content["top7_ids"])
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let eligible: Vec<String> = ideas
        .iter()
        .filter(|i| i["gate"]["passed"] == true)
        .take(7)
        .map(|i| s(i, "id").to_owned())
        .collect();
    let eligible_set: HashSet<String> = eligible.iter().cloned().collect();
    if eligible_set != top7_source {
        return Err(format!(
            "weighted ranking changed the curated top 7; Rust gives {eligible:?}, catalog has {:?}",
            top7_source
        )
        .into());
    }
    let source_map: HashMap<String, Value> = ideas
        .iter()
        .map(|i| (s(i, "id").to_owned(), i.clone()))
        .collect();
    for (rank, idea) in ideas.iter_mut().enumerate() {
        let id = s(idea, "id").to_owned();
        idea["rank"] = json!(rank + 1);
        if top7_source.contains(&id) {
            for (key, value) in source_map
                .get(&id)
                .ok_or("idea source missing")?
                .as_object()
                .ok_or("idea must be object")?
            {
                if idea.get(key).is_none() {
                    idea[key] = value.clone();
                }
            }
            idea["tier"] = json!("top7");
            idea["score"] = json!(round1(idea["weightedRaw"].as_f64().unwrap_or(0.0)));
            idea["concept"] = idea["hook"].clone();
            idea["audienceDetail"] = idea["audience"].clone();
            let repo_names: HashSet<String> = arr(&idea["repos"])
                .iter()
                .map(|r| s(r, "name").to_owned())
                .collect();
            let mut notes: Vec<Value> = arr(&idea["repoNotes"])
                .iter()
                .filter(|n| repo_names.contains(s(n, "name")))
                .cloned()
                .collect();
            let existing: HashSet<String> = notes.iter().map(|n| s(n, "name").to_owned()).collect();
            for repo in arr(&idea["repos"]) {
                let name = s(repo, "name");
                if existing.contains(name) {
                    continue;
                }
                let info = arr(&idea["radarApplied"])
                    .iter()
                    .find(|x| s(x, "repo") == name);
                let Some(info) = info else {
                    continue;
                };
                notes.push(json!({"name":name,"note":format!("مخزن تأییدشده از رادار GitHub ({})؛ {}. نقش پیشنهادی: {}. پیش از استفاده‌ی تجاری، کیفیت و مجوز را دوباره بررسی کنید.",s(info,"date"),if s(repo,"why").is_empty(){"تأیید انسانی در radar_decisions.json"}else{s(repo,"why")},s(repo,"role"))}));
            }
            idea["repoNotes"] = json!(notes);
            let full_gate = gate(idea, true);
            idea["gate"] = full_gate.clone();
            if full_gate["passed"] != true {
                return Err(format!("curated winner `{id}` fails the build gate").into());
            }
            let required = [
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
            ];
            for key in required {
                if idea.get(key).is_none_or(Value::is_null) {
                    return Err(format!("top7 idea `{id}` missing `{key}`").into());
                }
            }
            if arr(&idea["scenarios"]["rows"]).len() != 3 {
                return Err(format!("top7 idea `{id}` must have three financial scenarios").into());
            }
            for source_id in arr(&idea["sources"]).iter().filter_map(Value::as_str) {
                if !source_ids.contains(source_id) {
                    return Err(format!(
                        "top7 idea `{id}` references unknown source `{source_id}`"
                    )
                    .into());
                }
            }
            let repo_names: HashSet<&str> =
                arr(&idea["repos"]).iter().map(|r| s(r, "name")).collect();
            let notes: HashSet<&str> = arr(&idea["repoNotes"])
                .iter()
                .map(|r| s(r, "name"))
                .collect();
            if repo_names != notes {
                return Err(format!(
                    "top7 idea `{id}` repository notes do not match its repositories"
                )
                .into());
            }
        } else {
            idea["tier"] = json!(if rank < 14 { "shortlist" } else { "parked" });
            idea["decision"] = json!(if rank < 14 {
                "نیمه‌نهایی"
            } else {
                "کنار گذاشته شد"
            });
            idea["score"] = json!(round1(idea["weightedRaw"].as_f64().unwrap_or(0.0)));
        }
    }

    let mut distinct = HashMap::new();
    let mut sectors: HashMap<String, usize> = HashMap::new();
    for idea in &ideas {
        for repo in arr(&idea["repos"]) {
            distinct.insert(s(repo, "url").to_owned(), ());
        }
        *sectors.entry(s(idea, "sector").to_owned()).or_default() += 1;
    }
    let mut meta = content["meta"].clone();
    meta["generated_at"] = json!(utc_date());
    let crawl_path = data_dir.join("crawl_report.json");
    let crawl = if crawl_path.exists() {
        Some(serde_json::from_slice::<Value>(&fs::read(crawl_path)?)?)
    } else {
        None
    };
    if let Some(crawl) = crawl.as_ref() {
        let src:Vec<Value>=arr(&crawl["sources"]).iter().map(|x|json!({"name":x["name"],"url":x["url"],"ok":x["ok"],"http_status":x["http_status"],"status":x["status"],"bytes":x["bytes"],"sha256":x["sha256"],"raw_file":x["raw_file"],"error":x["error"],"query":x["query"],"items":x["parsed"]["count"].as_u64().or(x["parsed"]["apps"].as_u64())})).collect();
        meta["crawl"] = json!({"crawler":crawl["crawler"],"started_at":crawl["started_at"],"finished_at":crawl["finished_at"],"robots_aware":crawl["robots_aware"],"delay_ms":crawl["delay_ms"],"github_auth":crawl["github_auth"],"sources":src});
    }
    let registry_path = data_dir.join("rustyard_summary.json");
    let registry = if registry_path.exists() {
        Some(serde_json::from_slice::<Value>(&fs::read(registry_path)?)?)
    } else {
        None
    };
    let radar_view = if radar.is_null() {
        Value::Null
    } else {
        let mut r = radar.clone();
        r.as_object_mut()
            .ok_or("radar.json must be an object")?
            .remove("catalog");
        r["catalog_count"] = json!(arr(&radar["catalog"]).len());
        r["applied"] = applied_doc["applied"].clone();
        r["decision_errors"] = applied_doc["errors"].clone();
        let ideation_path = data_dir.join("ai_ideas.json");
        r["ideation"] = if ideation_path.is_file() {
            serde_json::from_slice(&fs::read(ideation_path)?)?
        } else {
            json!({"status":"not_run","candidates":[]})
        };
        r
    };
    let top7: Vec<Value> = ideas
        .iter()
        .filter(|i| s(i, "tier") == "top7")
        .cloned()
        .collect();
    let average = if top7.is_empty() {
        0.0
    } else {
        round1(
            top7.iter()
                .map(|i| i["score"].as_f64().unwrap_or(0.0))
                .sum::<f64>()
                / top7.len() as f64,
        )
    };
    let mut sector_obj = Map::new();
    for (k, v) in sectors {
        sector_obj.insert(k, json!(v));
    }
    let stats = json!({"ideas":ideas.len(),"top7":top7.len(),"shortlist":ideas.iter().filter(|i|s(i,"tier")=="shortlist").count(),"parked":ideas.iter().filter(|i|s(i,"tier")=="parked").count(),
        "repos":distinct.len(),"sources":arr(&content["sources"]).len(),"constraints":arr(&content["constraints"]).len(),"registry_apps":registry.as_ref().map(|r|num(&r["apps"])).unwrap_or(712),
        "avg_top7_score":average,"sectorCounts":Value::Object(sector_obj),"gate_passed_scored":ideas.iter().filter(|i|num(&i["scores"]["devcost"])>=6&&num(&i["scores"]["feasibility"])>=7&&num(&i["scores"]["speed"])>=6).count(),
        "radar_repos":radar_view["stats"]["radar_repos"].as_u64().unwrap_or(0),"radar_proposals":arr(&radar_view["proposals"]).len(),"radar_new_today":radar_view["stats"]["new_today"].as_u64().unwrap_or(0),"radar_applied":arr(&radar_view["applied"]).len()});
    meta["stats"] = stats;
    meta["registry"] = registry.unwrap_or(Value::Null);
    let dashboard = json!({"meta":meta,"constraints":content["constraints"],"sources":content["sources"],"ideas":ideas,"radar":radar_view});
    fs::create_dir_all(data_dir)?;
    output_json(&data_dir.join("dashboard.json"), &dashboard)?;
    output_json(&data_dir.join("sources.json"), &content["sources"])?;
    output_json(&data_dir.join("ideas.json"), &dashboard["ideas"])?;
    output_json(&data_dir.join("top7.json"), &json!(top7))?;
    println!(
        "dashboard: {} ideas | {} winners | {} repositories | {} sources",
        arr(&dashboard["ideas"]).len(),
        dashboard["meta"]["stats"]["top7"].as_u64().unwrap_or(0),
        distinct.len(),
        arr(&dashboard["sources"]).len()
    );
    Ok(())
}

pub fn rollback_ai_promotion(
    data_dir: &Path,
    content_path: &Path,
    promoted_id: &str,
) -> Result<(), Box<dyn Error>> {
    let history_path = data_dir.join("ai_promotion_history.json");
    let mut history: Value = serde_json::from_slice(&fs::read(&history_path)?)?;
    let event = history["events"]
        .as_array_mut()
        .ok_or("promotion history events must be an array")?
        .iter_mut()
        .rev()
        .find(|event| s(event, "promoted_id") == promoted_id && event["reverted_at"].is_null())
        .ok_or_else(|| format!("no active promotion found for `{promoted_id}`"))?;
    let replaced_id = s(event, "replaced_id").to_owned();
    let mut content: Value = serde_json::from_slice(&fs::read(content_path)?)?;
    if !arr(&content["ideas"])
        .iter()
        .any(|idea| s(idea, "id") == replaced_id)
    {
        return Err(format!("saved idea `{replaced_id}` is missing from content.json").into());
    }
    let top_ids = content["top7_ids"]
        .as_array_mut()
        .ok_or("top7_ids must be an array")?;
    let Some(slot) = top_ids
        .iter_mut()
        .find(|id| id.as_str() == Some(promoted_id))
    else {
        return Err(format!("promoted idea `{promoted_id}` is no longer in the top 7").into());
    };
    *slot = json!(replaced_id);
    content["ideas"]
        .as_array_mut()
        .ok_or("content ideas must be an array")?
        .retain(|idea| s(idea, "id") != promoted_id);
    event["reverted_at"] = json!(utc_date());
    output_json(&history_path, &history)?;
    output_json(content_path, &content)?;
    let ai_path = data_dir.join("ai_ideas.json");
    if ai_path.is_file() {
        let mut review: Value = serde_json::from_slice(&fs::read(&ai_path)?)?;
        review["promoted"] = json!(false);
        review["promotion_blocked"] = json!(true);
        review["promotion_reason"] = json!(format!(
            "ارتقای {promoted_id} برگردانده شد و {replaced_id} بازگشت."
        ));
        output_json(&ai_path, &review)?;
    }
    println!(
        "ideation: rolled back {promoted_id}; restored {replaced_id}; rebuild dashboard to publish"
    );
    Ok(())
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
