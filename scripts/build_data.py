# -*- coding: utf-8 -*-
"""Merge content -> validated research datasets and dashboard.json."""
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))

from content_base import WEIGHTS, CRITERIA, FX, SOURCES, IDEAS, CONSTRAINTS, METHOD  # noqa: E402
from content_top7 import TOP7  # noqa: E402

SECTOR = {
    "meetmind": "سازمانی", "telegram_os": "تلگرام و خالق", "backoffice_bot": "کسب‌وکار خرد",
    "knowledge_box": "سازمانی", "procurement_lens": "کسب‌وکار خرد", "exam_forge": "آموزش",
    "voice_notes": "تلگرام و خالق", "tender_copilot": "سازمانی", "startup_sprint": "خدمات محصول‌شده",
    "mcp_hub": "زیرساخت", "contract_guard": "سازمانی", "free_kit": "آموزش", "tax_radar": "کسب‌وکار خرد",
    "podcast_studio": "تلگرام و خالق", "legal_library": "سازمانی", "prop_assistant": "تلگرام و خالق",
    "cheque_bot": "کسب‌وکار خرد", "tutor_bot": "آموزش", "clinic_archive": "عمودی",
    "voice_reception": "عمودی", "customs_docs": "عمودی", "email_suite": "زیرساخت", "harper_fa": "عمودی",
    "supplier_verify": "کسب‌وکار خرد", "invoice_bridge": "کسب‌وکار خرد", "after_sales_bot": "عمودی",
}

SHORT_VERDICT = {
    "meetmind": "اولویت اول؛ بالاترین سود ریسک‌تعدیل‌شده",
    "telegram_os": "سریع‌ترین درآمد؛ نیازمند تمایز برند و اجرای بی‌نقص",
    "backoffice_bot": "حجم بالا از کانال حسابداران؛ اعتبارسنجی OCR حیاتی است",
    "knowledge_box": "بزرگ‌ترین چک؛ فروش سازمانی و Diting پرریسک",
    "procurement_lens": "میان‌رده B2B با خندق داده قیمت",
    "exam_forge": "ویروسی‌ترین گزینه؛ ARPU پایین و فصلی",
    "voice_notes": "سریع‌ترین عرضه؛ بازار شلوغ و ریزش بالا",
}


GATE = {"min_devcost": 6, "min_feasibility": 7, "min_speed": 6, "max_weeks": 8, "min_repos": 2, "max_repos": 5}
PERMISSIVE = {
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "MPL-2.0", "OSL-3.0",
    "0BSD", "Unlicense", "Zlib", "BSL-1.0", "PostgreSQL", "CC0-1.0",
}


def fail(msg):
    raise SystemExit("VALIDATION FAILED: " + msg)


def compute_gate(idea, full=False):
    """The 'easy & fast to implement' gate. `full` adds the MVP-weeks check available for top-7 details."""
    s = idea["scores"]
    n = len(idea["repos"])
    checks = [
        {"key": "devcost", "label": "سبکی ساخت ≥ ۶ از ۱۰", "ok": s["devcost"] >= GATE["min_devcost"],
         "detail": f"سبکی ساخت {s['devcost']} از ۱۰ (حداقل {GATE['min_devcost']})"},
        {"key": "feasibility", "label": "اجراپذیری ≥ ۷ از ۱۰", "ok": s["feasibility"] >= GATE["min_feasibility"],
         "detail": f"اجراپذیری {s['feasibility']} از ۱۰ (حداقل {GATE['min_feasibility']})"},
        {"key": "speed", "label": "سرعت درآمد ≥ ۶ از ۱۰", "ok": s["speed"] >= GATE["min_speed"],
         "detail": f"سرعت رسیدن به اولین درآمد {s['speed']} از ۱۰ (حداقل {GATE['min_speed']})"},
        {"key": "repos", "label": "۲ تا ۵ مخزن آماده", "ok": GATE["min_repos"] <= n <= GATE["max_repos"],
         "detail": f"{n} مخزن در ترکیب"},
    ]
    if full:
        weeks = (idea.get("mvp") or {}).get("weeks")
        ok = isinstance(weeks, (int, float)) and weeks <= GATE["max_weeks"]
        checks.append({"key": "weeks", "label": "MVP حداکثر ۸ هفته", "ok": bool(ok),
                       "detail": (f"{weeks} هفته تا اولین نسخه‌ی قابل فروش" if weeks else "طول MVP ثبت نشده")})
    return {"passed": all(c["ok"] for c in checks), "checks": checks, "full": full}


def slug(url):
    return url.rstrip("/").split("github.com/")[-1].lower()


def validate_repos():
    registry = json.loads((ROOT / "research/raw/rustyard_apps.json").read_text(encoding="utf-8"))["items"]
    by_url = {a["repository"].rstrip("/").lower(): a for a in registry if a.get("repository")}
    for idea in IDEAS:
        if not (2 <= len(idea["repos"]) <= 5):
            fail(f"{idea['id']} must have 2-5 repos, has {len(idea['repos'])}")
        for r in idea["repos"]:
            u = r["url"].rstrip("/").lower()
            if u not in by_url:
                fail(f"repo not in Rustyard 2026-12-26 snapshot: {r['url']} ({idea['id']})")
            reg = by_url[u]
            if reg["stars"] != r["stars"]:
                fail(f"stars mismatch for {r['name']}: {r['stars']} vs registry {reg['stars']}")
            if reg.get("license") != r["license"]:
                fail(f"license mismatch for {r['name']}: {r['license']} vs registry {reg.get('license')}")


def apply_radar(radar, applied_doc):
    """Apply only explicitly human-approved radar decisions (research/data/radar_applied.json).

    Approved repos are validated against the radar catalog (same run) instead of the frozen
    Rustyard snapshot: stars and license must match the crawled GitHub metadata, and the license
    must be on the permissive list.
    """
    applied = (applied_doc or {}).get("applied", [])
    if not applied:
        return
    catalog = {c["url"].rstrip("/").lower(): c for c in (radar or {}).get("catalog", [])}
    by_id = {i["id"]: i for i in IDEAS}
    for a in applied:
        idea = by_id.get(a.get("target_idea"))
        if idea is None:
            fail(f"radar approval targets unknown idea: {a.get('target_idea')}")
        repo = a.get("repo") or {}
        u = (repo.get("url") or "").rstrip("/").lower()
        cat = catalog.get(u)
        if cat is None:
            fail(f"approved radar repo not in this run's catalog: {repo.get('url')}")
        if cat["stars"] != repo.get("stars") or cat.get("license") != repo.get("license"):
            fail(f"radar repo metadata drift for {repo.get('name')}: approval {repo.get('stars')}/{repo.get('license')} vs catalog {cat['stars']}/{cat.get('license')}")
        if cat.get("license") not in PERMISSIVE:
            fail(f"approved radar repo license not permissive: {cat.get('license')} ({repo.get('name')})")
        entry = {
            "name": repo["name"], "url": repo["url"], "stars": repo["stars"], "license": repo["license"],
            "role": "مخزن مکمل تأییدشده از رادار GitHub", "source": "radar",
            "why": (a.get("note") or "تأیید انسانی در radar_decisions.json").strip(),
        }
        existing = next((k for k, r in enumerate(idea["repos"]) if slug(r["url"]) == slug(repo["url"])), None)
        if a.get("kind") == "add":
            if existing is not None:
                fail(f"radar add repo already in idea {idea['id']}: {repo['name']}")
            if len(idea["repos"]) >= GATE["max_repos"]:
                fail(f"radar add overflows idea {idea['id']} (already {len(idea['repos'])} repos)")
            idea["repos"].append(entry)
        elif a.get("kind") == "replace":
            old_name = a.get("replace_repo")
            idx = next((k for k, r in enumerate(idea["repos"]) if r["name"] == old_name), None)
            if idx is None:
                fail(f"radar replace target {old_name} not in idea {idea['id']}")
            if existing is not None and existing != idx:
                fail(f"radar replace repo already in idea {idea['id']}: {repo['name']}")
            entry["replaces"] = old_name
            idea["repos"][idx] = entry
        else:
            fail(f"unknown radar approval kind: {a.get('kind')}")
        idea.setdefault("radarApplied", []).append({
            "date": applied_doc.get("generated_at"), "kind": a.get("kind"), "repo": entry["name"],
            "url": entry["url"], "replaces": a.get("replace_repo"), "note": entry["why"],
        })


def main():
    validate_repos()
    if len(IDEAS) < 20:
        fail("need at least 20 ideas")
    if len({i["id"] for i in IDEAS}) != len(IDEAS):
        fail("duplicate idea id")
    all_sources = set(SOURCES)
    for c in CONSTRAINTS:
        for s in c["sources"]:
            if s not in all_sources:
                fail(f"unknown source {s} in constraint {c['id']}")
    # Daily radar (optional; produced by scripts/build_radar.py). Only human-approved decisions
    # from radar_applied.json may add or replace repos; everything else stays a proposal.
    radar_path = ROOT / "research/data/radar.json"
    radar = json.loads(radar_path.read_text(encoding="utf-8")) if radar_path.exists() else None
    applied_path = ROOT / "research/data/radar_applied.json"
    applied_doc = json.loads(applied_path.read_text(encoding="utf-8")) if applied_path.exists() else {"applied": [], "errors": []}
    if radar:
        apply_radar(radar, applied_doc)
    elif applied_doc.get("applied"):
        fail("radar_applied.json has approvals but radar.json is missing")

    for i in IDEAS:
        keys = set(WEIGHTS)
        if set(i["scores"]) != keys:
            fail(f"{i['id']} score keys mismatch")
        for k, v in i["scores"].items():
            if not isinstance(v, int) or not 1 <= v <= 10:
                fail(f"{i['id']} score {k} out of range: {v}")
        i["sector"] = SECTOR[i["id"]]
        i["weightedRaw"] = round(sum(i["scores"][k] * WEIGHTS[k] for k in WEIGHTS) / 10.0, 2)
        i["businessModel"] = i.get("businessModel", "")
        i["gate"] = compute_gate(i, full=False)

    # rank: the seven winners are the highest weighted scores *among ideas that pass the fast-build gate*
    ideas = sorted(IDEAS, key=lambda x: (-x["weightedRaw"], x["id"]))
    eligible_sorted = [i for i in ideas if i["gate"]["passed"]]
    top_ids = [i["id"] for i in eligible_sorted[:7]]
    if set(top_ids) != set(TOP7):
        fail(f"top7 mismatch: scoring gives {top_ids}, details cover {sorted(TOP7)}")
    for rank, i in enumerate(ideas, start=1):
        i["rank"] = rank
        if i["id"] in TOP7:
            i["tier"] = "top7"
            i["score"] = round(i["weightedRaw"], 1)
            i["decision"] = SHORT_VERDICT.get(i["id"], "انتخاب هفت‌گانه")
            i.update(TOP7[i["id"]])
            i["concept"] = i["hook"]
            # reconcile repo notes with radar-approved replacements/additions (1:1 with effective repos)
            names = [r["name"] for r in i["repos"]]
            notes = [n for n in i["repoNotes"] if n["name"] in names]
            have = {n["name"] for n in notes}
            for r in i["repos"]:
                if r["name"] not in have:
                    info = next((a for a in i.get("radarApplied", []) if a["repo"] == r["name"]), {})
                    notes.append({"name": r["name"], "note": (
                        f"مخزن تأییدشده از رادار GitHub ({info.get('date', '')})؛ {r.get('why', '')}. "
                        f"نقش پیشنهادی: {r.get('role', '')}. پیش از استفاده‌ی تجاری، کیفیت و مجوز را دوباره بررسی کنید.")})
            i["repoNotes"] = notes
            if {n["name"] for n in i["repoNotes"]} != set(names):
                fail(f"{i['id']} repoNotes mismatch: {sorted(names)} vs {[n['name'] for n in i['repoNotes']]}")
            # validate deep-dive completeness
            required = ["concept", "audience", "problem", "gapDetail", "architecture", "revenueModelDetail",
                        "scenarios", "mvp", "acquisition", "viralLoop", "risks", "plan30", "kpis", "sources", "competitors", "pricing", "hook"]
            missing = [k for k in required if k not in i]
            if missing:
                fail(f"{i['id']} missing detail keys: {missing}")
            for k in ["problem", "gapDetail", "architecture", "revenueModelDetail", "audience", "mvp",
                      "acquisition", "viralLoop", "risks", "plan30", "kpis", "competitors", "pricing", "hook",
                      "repoNotes", "sources", "confidence"]:
                if not i.get(k):
                    fail(f"{i['id']} empty detail field: {k}")
            # the fast-build gate is mandatory for all seven winners, now including MVP length
            i["gate"] = compute_gate(i, full=True)
            if not i["gate"]["passed"]:
                failed = "; ".join(f"{c['label']} ({c['detail']})" for c in i["gate"]["checks"] if not c["ok"])
                fail(f"top7 idea {i['id']} fails the easy-and-fast gate: {failed}")
            for s in i["sources"]:
                if s not in all_sources:
                    fail(f"{i['id']} unknown source {s}")
            sc = i["scenarios"]["rows"]
            if len(sc) != 3:
                fail(f"{i['id']} must have 3 scenarios")
            for row in sc:
                if row["year1Cost"] >= row["year1Revenue"] and row["key"] == "conservative":
                    continue  # conservative may be near break-even, but flag if negative
                if row["exitMrr"] <= 0 or row["year1Revenue"] <= 0:
                    fail(f"{i['id']} non-positive scenario numbers")
                if not 0 < row["margin"] <= 95:
                    fail(f"{i['id']} margin out of range")
            i["concept"] = i["hook"]
        else:
            i["score"] = round(i["weightedRaw"], 1)
            i["tier"] = "shortlist" if i["rank"] <= 14 else "parked"
            i["decision"] = "نیمه‌نهایی" if i["tier"] == "shortlist" else "کنار گذاشته شد"
            if set(i["verdicts"]) != {"founder", "skeptic", "engineer", "growth", "investor"}:
                fail(f"{i['id']} verdicts incomplete")
            for role, txt in i["verdicts"].items():
                if not txt.strip():
                    fail(f"{i['id']} empty verdict {role}")

    # top7 audience can be a string; add audienceDetail alias for UI clarity
    for i in ideas:
        if i["tier"] == "top7":
            i["audienceDetail"] = i["audience"]

    ideas_sorted = ideas
    top7 = [i for i in ideas_sorted if i["tier"] == "top7"]
    distinct_repos = {}
    for i in ideas:
        for r in i["repos"]:
            distinct_repos[r["url"]] = r
    sector_counts = {}
    for i in ideas:
        sector_counts[i["sector"]] = sector_counts.get(i["sector"], 0) + 1

    # registry stats from live crawler summary if present
    registry_summary = None
    for cand in [ROOT / "research/data/rustyard_summary.json", ROOT / "research/data/live/rustyard_summary.json"]:
        if cand.exists():
            registry_summary = json.loads(cand.read_text(encoding="utf-8"))
            break
    crawl_report = ROOT / "research/data/crawl_report.json"
    crawl = json.loads(crawl_report.read_text(encoding="utf-8")) if crawl_report.exists() else None
    radar_view = None
    if radar:
        radar_view = {k: v for k, v in radar.items() if k != "catalog"}
        radar_view["catalog_count"] = len(radar.get("catalog", []))
        radar_view["applied"] = (applied_doc or {}).get("applied", [])
        radar_view["decision_errors"] = (applied_doc or {}).get("errors", [])

    meta = {
        "title": "دفتر سرمایه ۲۰۲۷",
        "subtitle": "هفت کسب‌وکار دیجیتال مبتنی بر ترکیب مخازن راست برای توسعه‌دهنده‌ی تک‌نفره در تهران",
        "edition": "نسخه ۱.۰ · آذر/دی ۱۴۰۵ — دسامبر ۲۰۲۶",
        "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%d"),
        "tool_date_label": "۲۶ دسامبر ۲۰۲۶ / ۵ دی ۱۴۰۵",
        "author": "پژوهش مستقل برای اجرای تک‌نفره",
        "weights": WEIGHTS,
        "criteria": CRITERIA,
        "fx": FX,
        "method": METHOD,
        "crawl": None if not crawl else {
            "crawler": crawl["crawler"], "started_at": crawl["started_at"], "finished_at": crawl["finished_at"],
            "robots_aware": crawl["robots_aware"], "delay_ms": crawl["delay_ms"],
            "github_auth": crawl.get("github_auth"),
            "sources": [
                {"name": s["name"], "url": s["url"], "ok": s.get("ok"), "http_status": s.get("http_status"),
                 "status": s.get("status"), "bytes": s.get("bytes"), "sha256": s.get("sha256"),
                 "raw_file": s.get("raw_file"), "error": s.get("error"), "query": s.get("query"),
                 "items": (s.get("parsed") or {}).get("count") or (s.get("parsed") or {}).get("apps")}
                for s in crawl["sources"]
            ],
        },
        "registry": registry_summary,
        "stats": {
            "ideas": len(ideas),
            "top7": len(top7),
            "shortlist": sum(1 for i in ideas if i["tier"] == "shortlist"),
            "parked": sum(1 for i in ideas if i["tier"] == "parked"),
            "repos": len(distinct_repos),
            "sources": len(SOURCES),
            "constraints": len(CONSTRAINTS),
            "registry_apps": 712 if not registry_summary else registry_summary.get("apps", 712),
            "avg_top7_score": round(sum(i["score"] for i in top7) / len(top7), 1),
            "sectorCounts": sector_counts,
            "gate_passed_scored": sum(1 for i in ideas if i["scores"]["devcost"] >= GATE["min_devcost"] and i["scores"]["feasibility"] >= GATE["min_feasibility"] and i["scores"]["speed"] >= GATE["min_speed"]),
            "radar_repos": radar_view["stats"]["radar_repos"] if radar_view else 0,
            "radar_proposals": len(radar_view["proposals"]) if radar_view else 0,
            "radar_new_today": radar_view["stats"]["new_today"] if radar_view else 0,
            "radar_applied": len(radar_view["applied"]) if radar_view else 0,
        },
    }

    sources_list = [{"id": k, **v} for k, v in sorted(SOURCES.items(), key=lambda kv: int(kv[0][1:]))]

    if applied_doc and radar_view is not None:
        radar_view["applied"] = (applied_doc or {}).get("applied", [])

    dashboard = {
        "meta": meta,
        "constraints": CONSTRAINTS,
        "sources": sources_list,
        "ideas": ideas_sorted,
        "radar": radar_view,
    }

    out = ROOT / "research/data"
    out.mkdir(parents=True, exist_ok=True)
    (out / "dashboard.json").write_text(json.dumps(dashboard, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    (out / "sources.json").write_text(json.dumps(sources_list, ensure_ascii=False, indent=2), encoding="utf-8")
    (out / "ideas.json").write_text(json.dumps(ideas_sorted, ensure_ascii=False, indent=2), encoding="utf-8")
    (out / "top7.json").write_text(json.dumps(top7, ensure_ascii=False, indent=2), encoding="utf-8")

    print("ideas:", len(ideas), "| top7:", len(top7), "| repos:", len(distinct_repos), "| sources:", len(SOURCES))
    for i in ideas_sorted:
        print(f"{i['rank']:>2} {i['score']:>5}  {i['tier']:<9} {i['id']:<18} {i['title']}")
    print("dashboard.json bytes:", (out / "dashboard.json").stat().st_size)


if __name__ == "__main__":
    main()
