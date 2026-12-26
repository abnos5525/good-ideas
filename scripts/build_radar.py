#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Daily radar: turn raw GitHub search snapshots into transparent, human-reviewed proposals.

Reads   research/data/crawl_report.json + research/data/live/github_radar_*.json
        research/data/radar_state.json        (rolling memory, written back)
        research/data/radar_decisions.json    (human approvals; never edited here)
Writes  research/data/radar.json              (dashboard payload)
        research/data/radar_state.json        (updated seen-repos + daily history)
        research/data/radar_applied.json      (approved decisions, consumed by build_data.py)

Everything here is a heuristic computed from public GitHub metadata (stars, license, dates,
description, topics). It is NOT a market score and never enters the 26-idea ranking until a
human approves a decision; build_data.py only applies entries listed in radar_applied.json.
"""
import json
import re
import sys
from datetime import date, datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "research/data"
LIVE = DATA / "live"
sys.path.insert(0, str(Path(__file__).resolve().parent))

from content_base import IDEAS  # noqa: E402

TODAY = datetime.now(timezone.utc).date()

# Gate thresholds for a radar candidate (mirrors METHOD["gates"] in content_base.py).
MATCH_THRESHOLD = 45
MIN_STARS = 80
MAX_PUSHED_DAYS = 60
MAX_CREATED_DAYS = 540
PERMISSIVE = {
    "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "MPL-2.0", "OSL-3.0",
    "0BSD", "Unlicense", "Zlib", "BSL-1.0", "PostgreSQL", "CC0-1.0",
}

QUERY_LABELS = {
    "github_radar_rising": ("تازه‌های نوظهور", "ساخته‌شده در ۳۰ روز اخیر · ≥۶۰ ستاره"),
    "github_radar_modern": ("موج مدرن", "ساخته‌شده در ۱۸۰ روز اخیر · ≥۳۰۰ ستاره"),
    "github_radar_ai": ("هوش مصنوعی", "موضوع ai · ≥۱۵۰ ستاره · فعال در ۴۵ روز اخیر"),
    "github_radar_cli": ("ابزارهای خط فرمان", "موضوع cli · ≥۲۰۰ ستاره · فعال در ۴۵ روز اخیر"),
}

# English search terms per idea. Repo metadata (name, description, topics) is English, so Persian
# titles cannot be matched directly; these keywords are the bridge. Matching is deliberately strict
# (word-boundary regex) and the matched terms are shown to the reviewer in the dashboard.
IDEA_KEYWORDS = {
    # Each keyword carries a weight (1 = generic, 3 = idea-defining). Score = 15 ? ?weights + star/recency
    # bonuses, capped at 100; a single generic word can never pass the 45-point threshold on its own.
    "meetmind": {"meeting": 3, "meetings": 3, "transcript": 3, "transcription": 2, "transcribe": 2, "whisper": 2, "diarization": 3, "minutes": 2, "speech": 1, "asr": 1, "recorder": 1},
    "telegram_os": {"telegram": 3, "miniapp": 3, "bot": 1, "bots": 1, "storefront": 2, "subscription": 1, "commerce": 2, "shop": 1},
    "backoffice_bot": {"receipt": 2, "receipts": 2, "accounting": 3, "bookkeeping": 3, "expense": 2, "expenses": 2, "ledger": 2, "cheque": 3, "checks": 1, "invoicing": 2, "ocr": 2},
    "knowledge_box": {"rag": 3, "retrieval": 2, "knowledge": 1, "vector": 1, "embeddings": 2, "qdrant": 3, "semantic": 1, "memory": 1, "search": 1, "mcp": 1},
    "procurement_lens": {"procurement": 3, "rfq": 3, "quote": 2, "quotes": 2, "purchasing": 2, "purchase": 1, "supplier": 1, "suppliers": 1, "pricing": 1, "comparison": 1, "tender": 2},
    "exam_forge": {"exam": 3, "exams": 3, "quiz": 3, "quizzes": 3, "worksheet": 2, "flashcard": 2, "flashcards": 2, "teacher": 2, "study": 1, "education": 1, "learning": 1, "grading": 2},
    "voice_notes": {"audio": 1, "voice": 1, "speech": 2, "transcribe": 2, "transcription": 2, "podcast": 1, "subtitle": 2, "subtitles": 2, "captions": 2, "tts": 2, "whisper": 2, "reels": 1},
    "tender_copilot": {"tender": 3, "tenders": 3, "bid": 2, "bidding": 2, "procurement": 2, "contract": 1, "contracts": 1, "document": 1},
    "startup_sprint": {"self-hosted": 2, "selfhosted": 2, "docker": 1, "ollama": 2, "inference": 1, "assistant": 1, "rag": 2, "agent": 1, "agents": 1, "local": 1, "llm": 1},
    "mcp_hub": {"mcp": 3, "gateway": 2, "proxy": 1, "filesystem": 1, "router": 2},
    "contract_guard": {"contract": 2, "contracts": 2, "legal": 2, "law": 1, "clause": 3, "clauses": 3, "compliance": 2, "audit": 1, "pdf": 1},
    "free_kit": {"offline": 3, "education": 2, "learning": 1, "self-hosted": 2, "inference": 1},
    "tax_radar": {"tax": 3, "vat": 2, "invoice": 1, "invoices": 1, "invoicing": 1, "compliance": 1, "regulation": 2, "accounting": 1},
    "podcast_studio": {"podcast": 3, "audio": 2, "video": 1, "subtitle": 2, "subtitles": 2, "clips": 2, "clip": 1, "transcription": 2, "reels": 2, "captions": 2, "ffmpeg": 2},
    "legal_library": {"legal": 2, "law": 2, "lawyer": 3, "court": 2, "regulation": 2, "compliance": 1, "contract": 1, "contracts": 1},
    "prop_assistant": {"proposal": 3, "proposals": 3, "portfolio": 2, "resume": 2, "template": 1, "pdf": 1},
    "cheque_bot": {"cheque": 3, "bank": 2, "banking": 2, "payment": 1, "payments": 1, "invoice": 1, "receipt": 1, "finance": 1},
    "tutor_bot": {"tutor": 3, "tutoring": 3, "language": 2, "english": 2, "flashcard": 2, "flashcards": 2, "pronunciation": 3, "education": 1, "learning": 1},
    "clinic_archive": {"clinic": 3, "medical": 2, "health": 2, "patient": 3, "patients": 3, "records": 1, "archive": 1, "ocr": 2, "pdf": 1},
    "voice_reception": {"phone": 2, "call": 2, "calls": 2, "reception": 3, "voicemail": 3, "telephony": 3, "sip": 2},
    "customs_docs": {"customs": 3, "tariff": 3, "import": 1, "export": 1, "logistics": 2, "shipping": 2, "freight": 2, "trade": 1},
    "email_suite": {"email": 3, "mail": 2, "inbox": 2, "calendar": 1, "contacts": 1, "imap": 3, "smtp": 2, "maildir": 3},
    "harper_fa": {"grammar": 3, "proofreading": 3, "persian": 3, "farsi": 3, "spellcheck": 3, "writing": 1, "nlp": 1, "text": 1},
    "supplier_verify": {"supplier": 2, "suppliers": 2, "registry": 2, "verification": 1, "lookup": 1, "osint": 2, "company": 1, "business": 1},
    "invoice_bridge": {"invoice": 2, "invoices": 2, "invoicing": 2, "billing": 2, "tax": 2, "accounting": 1, "e-invoice": 3, "einvoice": 3},
    "after_sales_bot": {"warranty": 3, "repair": 2, "support": 1, "ticket": 1, "tickets": 1, "crm": 2, "helpdesk": 3, "customer": 1, "customers": 1},
}

# Seed themes for repos that match no idea: pairs of strong repos around one theme become an idea seed.
THEMES = {
    "agent": ("دستیارهای عامل و MCP", ["agent", "agents", "agentic", "mcp", "llm", "claude", "codex", "copilot", "assistant"]),
    "documents": ("سند، PDF و ویرایشگر", ["pdf", "document", "documents", "word", "office", "ocr", "editor", "markdown"]),
    "media": ("صدا، تصویر و ویدئو", ["audio", "video", "voice", "speech", "podcast", "music", "photo", "image", "subtitle", "transcribe"]),
    "infra": ("زیرساخت و داده", ["database", "storage", "search", "server", "proxy", "docker", "container", "runtime", "vector", "sql"]),
    "devtools": ("توسعه‌دهنده و ترمینال", ["terminal", "cli", "shell", "git", "code", "build", "debug", "compiler", "tui"]),
    "desktop": ("دسکتاپ و سیستم‌عامل", ["windows", "macos", "linux", "desktop", "files", "file", "explorer", "driver", "taskbar"]),
    "productivity": ("بهره‌وری و تیم", ["notes", "email", "calendar", "task", "tasks", "project", "workspace", "knowledge", "wiki"]),
}

KIND_LABEL = {"add": "افزودن به ترکیب", "replace": "جایگزینی ضعیف‌ترین مخزن"}


def load_json(path, default=None):
    if not path.exists():
        return default
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path, obj, pretty=False):
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2 if pretty else None), encoding="utf-8")


def repo_slug(url):
    return url.rstrip("/").split("github.com/")[-1].lower()


def parse_day(s):
    if not s:
        return None
    try:
        return datetime.strptime(s[:10], "%Y-%m-%d").date()
    except ValueError:
        return None


def days_since(d):
    return (TODAY - d).days if d else None


def keyword_hit(text, word):
    return re.search(r"(?<![a-z0-9])" + re.escape(word.lower()) + r"(?![a-z0-9])", text) is not None


def repo_text(r):
    parts = [r.get("full_name") or "", r.get("description") or "", " ".join(r.get("topics") or [])]
    return " ".join(parts).lower()


def stars_bonus(stars):
    if stars >= 5000:
        return 10
    if stars >= 1000:
        return 8
    if stars >= 300:
        return 5
    if stars >= 100:
        return 2
    return 0


def match_ideas(repo):
    text = repo_text(repo)
    stars = int(repo.get("stars") or 0)
    pushed = days_since(parse_day(repo.get("pushed_at")))
    fresh_activity = 4 if pushed is not None and pushed <= 30 else 0
    out = []
    for idea in IDEAS:
        words = IDEA_KEYWORDS.get(idea["id"], {})
        shared = [(w, wt) for w, wt in words.items() if keyword_hit(text, w)]
        if not shared:
            continue
        weight_sum = sum(wt for _, wt in shared)
        score = min(100, 15 * weight_sum + stars_bonus(stars) + fresh_activity)
        out.append({
            "idea_id": idea["id"],
            "idea_title": idea["title"],
            "score": score,
            "weight_sum": weight_sum,
            "shared": [w for w, _ in shared][:8],
            "repos_count": len(idea["repos"]),
        })
    out.sort(key=lambda m: (-m["score"], -m["weight_sum"], m["idea_id"]))
    return out


def gate_for(repo, best_match):
    stars = int(repo.get("stars") or 0)
    lic = repo.get("license")
    created_days = days_since(parse_day(repo.get("created_at")))
    pushed_days = days_since(parse_day(repo.get("pushed_at")))
    checks = [
        {"key": "license", "label": "مجوز روشن و تجاری", "ok": lic in PERMISSIVE,
         "detail": (f"{lic} — اجازه‌ی استفاده‌ی تجاری با نگه‌داشتن اعلان مجوز" if lic in PERMISSIVE else f"مجوز «{lic or 'نامشخص'}» برای ورود مستقیم به محصول تأیید نیست")},
        {"key": "stars", "label": f"محبوبیت ≥ {MIN_STARS} ستاره", "ok": stars >= MIN_STARS, "detail": f"{stars:,} ستاره در لحظه‌ی خزش"},
        {"key": "active", "label": f"فعال در {MAX_PUSHED_DAYS} روز اخیر", "ok": (not repo.get("archived")) and pushed_days is not None and pushed_days <= MAX_PUSHED_DAYS,
         "detail": ("آرشیوشده" if repo.get("archived") else (f"آخرین push: {pushed_days} روز پیش" if pushed_days is not None else "تاریخ push نامشخص"))},
        {"key": "modern", "label": f"مدرن (ساخت ≤ {MAX_CREATED_DAYS} روز پیش)", "ok": created_days is not None and created_days <= MAX_CREATED_DAYS,
         "detail": (f"{created_days} روز از ساخت" if created_days is not None else "تاریخ ساخت نامشخص")},
        {"key": "match", "label": f"تطابق با یکی از ۲۶ ایده ≥ {MATCH_THRESHOLD}", "ok": bool(best_match and best_match["score"] >= MATCH_THRESHOLD),
         "detail": (f"بهترین تطابق: «{best_match['idea_title']}» با امتیاز {best_match['score']} از ۱۰۰" if best_match else "هیچ کلیدواژه‌ای با عنوان‌ها/مخازن ایده‌ها نخورد")},
    ]
    return {"passed": all(c["ok"] for c in checks), "checks": checks}


def compact_repo(r):
    return {
        "full_name": r["full_name"], "url": r["url"], "name": r.get("name") or r["full_name"].split("/")[-1],
        "stars": r["stars"], "license": r.get("license"), "description": r.get("description") or "",
        "topics": (r.get("topics") or [])[:6], "created_at": r["created_at"], "pushed_at": r["pushed_at"],
    }


def main():
    report = load_json(DATA / "crawl_report.json", {}) or {}
    crawler_sources = report.get("sources", [])
    radar_sources = [s for s in crawler_sources if s.get("name", "").startswith("github_radar_")]
    if not radar_sources:
        raise SystemExit("RADAR: no github_radar_* sources in crawl_report.json — run the crawler first")

    # --- 1. collect radar repos from validated raw files --------------------------------
    queries, radar = [], {}
    for s in radar_sources:
        name = s["name"]
        label, desc = QUERY_LABELS.get(name, (name, ""))
        raw_rel = s.get("raw_file")
        raw = load_json(DATA / raw_rel, {}) if raw_rel and s.get("ok") else {}
        items = raw.get("items", []) if isinstance(raw, dict) else []
        repos = []
        for it in items:
            full = it.get("full_name")
            url = it.get("html_url") or (f"https://github.com/{full}" if full else None)
            if not full or not url or it.get("fork") or it.get("archived"):
                continue
            lic = (it.get("license") or {}).get("spdx_id") if isinstance(it.get("license"), dict) else None
            rec = {
                "full_name": full, "url": url, "name": full.split("/")[-1], "stars": int(it.get("stargazers_count") or 0),
                "forks": int(it.get("forks_count") or 0), "license": lic if lic and lic != "NOASSERTION" else None,
                "description": it.get("description") or "", "topics": it.get("topics") or [],
                "created_at": it.get("created_at") or "", "pushed_at": it.get("pushed_at") or "",
                "archived": bool(it.get("archived")), "homepage": it.get("homepage") or "",
            }
            repos.append(rec)
            prev = radar.get(full.lower())
            if prev is None:
                rec["sources"] = [name]
                radar[full.lower()] = rec
            elif name not in prev["sources"]:
                prev["sources"].append(name)
                # keep the highest star count seen in this run
                if rec["stars"] > prev["stars"]:
                    prev["stars"] = rec["stars"]
                    prev["pushed_at"] = rec["pushed_at"]
            # keep the max star count for the query summary too
        queries.append({
            "name": name, "label": label, "scope": desc, "query": s.get("query") or "",
            "url": s.get("url"), "ok": bool(s.get("ok")), "http_status": s.get("http_status"),
            "status": s.get("status") or ("ok" if s.get("ok") else (s.get("parsed") or {}).get("error")),
            "total_count": raw.get("total_count") if isinstance(raw, dict) else None,
            "returned": len(items), "fetched_at": s.get("fetched_at"),
        })

    if not radar:
        raise SystemExit("RADAR: all GitHub radar queries failed — keeping previous radar.json untouched")

    # --- 2. rolling state: first-seen dates, star deltas, daily history -----------------
    prior = load_json(DATA / "radar_state.json", {}) or {}
    seen = prior.get("repos", {}) or {}
    history = prior.get("history", []) or []
    today_s = TODAY.isoformat()
    new_today_names = []
    for key, r in radar.items():
        st = seen.get(key)
        if st is None:
            seen[key] = {"full_name": r["full_name"], "url": r["url"], "first_seen": today_s, "last_seen": today_s,
                         "stars": r["stars"], "stars_first": r["stars"], "license": r["license"],
                         "description": r["description"], "created_at": r["created_at"]}
            new_today_names.append(r["full_name"])
        else:
            st.update({"last_seen": today_s, "stars": r["stars"], "license": r["license"],
                       "description": r["description"], "created_at": r["created_at"]})

    # --- 3. compare with the existing portfolio -----------------------------------------
    known = {}  # slug -> idea summary
    for idea in IDEAS:
        for repo in idea["repos"]:
            known[repo_slug(repo["url"])] = {"idea_id": idea["id"], "repo_name": repo["name"], "stars": repo["stars"]}

    candidates, rejected, unmatched_quality = [], [], []
    for key, r in sorted(radar.items(), key=lambda kv: (-kv[1]["stars"], kv[0])):
        if key in known:
            continue
        matches = match_ideas(r)
        best = matches[0] if matches else None
        gate = gate_for(r, best)
        created_days = days_since(parse_day(r["created_at"]))
        pushed_days = days_since(parse_day(r["pushed_at"]))
        item = compact_repo(r)
        item.update({"created_days": created_days, "pushed_days": pushed_days, "sources": r["sources"],
                     "matches": matches[:3], "match": best, "gate": gate, "kind": None, "replace_repo": None})
        if best and best["score"] >= MATCH_THRESHOLD:
            idea = next(i for i in IDEAS if i["id"] == best["idea_id"])
            if len(idea["repos"]) < 5:
                item["kind"] = "add"
                item["reason"] = (f"بین ۲ تا ۵ مخزن جای خالی دارد؛ «{r['full_name']}» با کلیدواژه‌های "
                                  f"{'، '.join(best['shared'])} به «{idea['title']}» می‌خورد و می‌تواند مخزن مکمل تازه باشد.")
            else:
                weakest = min(idea["repos"], key=lambda x: (x["stars"], x["name"]))
                item["kind"] = "replace"
                item["replace_repo"] = {"name": weakest["name"], "stars": weakest["stars"], "url": weakest["url"],
                                         "role": weakest.get("role", "")}
                item["reason"] = (f"سبد این ایده پر است (۵ مخزن)؛ ضعیف‌ترین مخزن از نظر ستاره «{weakest['name']}» ({weakest['stars']:,} ستاره) است. "
                                  f"«{r['full_name']}» با {'، '.join(best['shared'])} پیشنهاد جایگزینی است؛ اول باید نقش و مجوزش با «{weakest['name']}» مقایسه شود.")
            item["decision"] = "pending"
            candidates.append(item)
            if gate["passed"]:
                pass
            else:
                rejected.append(item)
        else:
            failed = [c for c in gate["checks"] if not c["ok"]]
            item["decision"] = "none"
            item["reason"] = "هیچ تطابق کافی با ۲۶ ایده نداشت؛ فقط برای بذر ایده‌ی تازه بررسی می‌شود."
            rejected.append(item)
            if gate["passed"] or all(c["ok"] for c in gate["checks"] if c["key"] != "match"):
                unmatched_quality.append(r)

    # --- 4. idea seeds: two strong unmatched repos sharing a theme ----------------------
    seeds = []
    theme_hits = {}
    for r in unmatched_quality:
        text = repo_text(r)
        for tkey, (tlabel, words) in THEMES.items():
            hit = [w for w in words if keyword_hit(text, w)]
            if hit:
                theme_hits.setdefault(tkey, []).append((r, hit))
    for tkey, entries in theme_hits.items():
        entries.sort(key=lambda x: (-x[0]["stars"], x[0]["full_name"]))
        if len(entries) < 2:
            continue
        (r1, h1), (r2, h2) = entries[0], entries[1]
        tlabel, _ = THEMES[tkey]
        shared = sorted(set(h1) & set(h2)) or sorted(set(h1 + h2))[:4]
        seeds.append({
            "theme": tkey, "label": tlabel,
            "repos": [compact_repo(r1), compact_repo(r2)],
            "shared_terms": shared,
            "reason": (f"هر دو با تم «{tlabel}» ({'، '.join(shared)}) جورند و به هیچ‌کدام از ۲۶ ایده‌ی فعلی نچسبیدند؛ "
                       "نامزد ساخت یک ایده‌ی تازه‌اند، نه امتیاز وزنی."),
        })
    seeds.sort(key=lambda s: -(s["repos"][0]["stars"] + s["repos"][1]["stars"]))
    seeds = seeds[:3]

    # --- 5. human decisions → radar_applied.json (only explicit approvals are applied) --
    decisions_doc = load_json(DATA / "radar_decisions.json", {"version": 1, "decisions": []}) or {}
    applied, decision_errors, approved_keys = [], [], set()
    ideas_by_id = {i["id"]: i for i in IDEAS}
    for idx, dec in enumerate(decisions_doc.get("decisions", [])):
        if dec.get("decision") != "approve":
            continue
        full = (dec.get("full_name") or "").strip()
        key = full.lower()
        rank = next((c for c in candidates if c["full_name"].lower() == key), None)
        if rank is None:
            decision_errors.append(f"decision #{idx}: «{full}» در نتایج رادار امروز نیست")
            continue
        idea = ideas_by_id.get(dec.get("target_idea"))
        if idea is None:
            decision_errors.append(f"decision #{idx}: ایده‌ی «{dec.get('target_idea')}» وجود ندارد")
            continue
        kind = dec.get("kind") or rank["kind"]
        replace_name = dec.get("replace_repo")
        if kind == "add" and len(idea["repos"]) >= 5:
            decision_errors.append(f"decision #{idx}: «{idea['id']}» پر است؛ برای افزودن باید یکی جایگزین شود")
            continue
        if kind == "replace":
            if not replace_name or not any(x["name"] == replace_name for x in idea["repos"]):
                decision_errors.append(f"decision #{idx}: مخزن جایگزین‌شونده «{replace_name}» در «{idea['id']}» نیست")
                continue
        if not rank["gate"]["passed"]:
            failed = "، ".join(c["label"] for c in rank["gate"]["checks"] if not c["ok"])
            decision_errors.append(f"decision #{idx}: «{full}» از گیت رد نمی‌شود ({failed})")
            continue
        if key in approved_keys:
            decision_errors.append(f"decision #{idx}: تصمیم تکراری برای «{full}»")
            continue
        approved_keys.add(key)
        rank["decision"] = "approved"
        rank["kind"] = kind
        if kind == "replace" and replace_name:
            item_repo = next(x for x in idea["repos"] if x["name"] == replace_name)
            rank["replace_repo"] = {"name": item_repo["name"], "stars": item_repo["stars"], "url": item_repo["url"], "role": item_repo.get("role", "")}
        applied.append({
            "full_name": rank["full_name"], "kind": kind, "target_idea": idea["id"], "replace_repo": replace_name if kind == "replace" else None,
            "approved_at": dec.get("approved_at") or today_s, "note": dec.get("note") or "",
            "repo": {"name": rank["name"], "url": rank["url"], "stars": rank["stars"], "license": rank["license"],
                     "description": rank["description"], "full_name": rank["full_name"]},
            "reason": rank["reason"],
        })

    # Up to two proposals per target idea, then the best eight overall (diverse radar, not eight MCP tools).
    ranked = [c for c in candidates if c["gate"]["passed"] and c["decision"] == "pending"]
    ranked.sort(key=lambda c: (-c["match"]["score"], 0 if c["kind"] == "add" else 1, -c["stars"], c["full_name"]))
    proposals, per_idea = [], {}
    for c in ranked:
        tid = c["match"]["idea_id"]
        if per_idea.get(tid, 0) >= 2:
            continue
        per_idea[tid] = per_idea.get(tid, 0) + 1
        proposals.append(c)
        if len(proposals) >= 8:
            break

    # rejected list for transparency: pending-but-failed first, then unmatched (by stars), compact
    gate_failed = [c for c in rejected if c["match"]]
    gate_failed.sort(key=lambda c: (-c["match"]["score"], -c["stars"]))
    others = [c for c in rejected if not c["match"]]
    others.sort(key=lambda c: (-c["stars"], c["full_name"]))
    recent = []
    for c in gate_failed:
        c["failed_labels"] = [k["label"] for k in c["gate"]["checks"] if not k["ok"]]
        recent.append(c)
    for c in others:
        c["failed_labels"] = ["تطابق کافی با ۲۶ ایده"] + [k["label"] for k in c["gate"]["checks"] if not k["ok"]]
        recent.append(c)
    recent = recent[:8]

    # --- 6. history + state --------------------------------------------------------------
    new_visible = sum(1 for k in new_today_names if k.lower() not in known)
    entry = {"date": today_s, "radar_repos": len(radar), "new_to_portfolio": len(candidates),
             "new_today": new_visible, "proposals": len(proposals), "stars_total": sum(r["stars"] for r in radar.values())}
    history = [h for h in history if h.get("date") != today_s] + [entry]
    history = history[-60:]
    state = {"updated_at": today_s, "first_run": prior.get("first_run", today_s),
             "repos": seen, "history": history}
    write_json(DATA / "radar_state.json", state)

    applied_doc = {"generated_at": today_s, "applied": applied, "errors": decision_errors}
    write_json(DATA / "radar_applied.json", applied_doc, pretty=True)

    stats = {
        "radar_repos": len(radar), "known_in_radar": sum(1 for k in radar if k in known),
        "new_to_portfolio": len(candidates), "new_today": new_visible, "proposals": len(proposals),
        "add": sum(1 for p in proposals if p["kind"] == "add"), "replace": sum(1 for p in proposals if p["kind"] == "replace"),
        "seeds": len(seeds), "tracked": len(seen), "days_tracked": len(history),
        "applied": len(applied), "gate_failed": len(gate_failed), "unmatched": len(others),
        "license_unknown": sum(1 for r in radar.values() if r.get("license") not in PERMISSIVE),
    }

    # compact "known" list so the UI can show which portfolio repos the radar re-discovered
    known_in_radar = [{
        "full_name": radar[k]["full_name"], "url": radar[k]["url"], "stars": radar[k]["stars"],
        "license": radar[k]["license"], "idea_id": known[k]["idea_id"], "repo_name": known[k]["repo_name"],
    } for k in radar if k in known]

    payload = {
        "generated_at": today_s,
        "policy": {"match_threshold": MATCH_THRESHOLD, "min_stars": MIN_STARS, "max_pushed_days": MAX_PUSHED_DAYS,
                   "max_created_days": MAX_CREATED_DAYS, "permissive_licenses": sorted(PERMISSIVE),
                   "max_repos_per_idea": 5},
        "queries": queries,
        "stats": stats,
        "proposals": proposals,
        "recent": recent,
        "seeds": seeds,
        "known_in_radar": known_in_radar,
        "catalog": [{
            "full_name": r["full_name"], "url": r["url"], "stars": r["stars"], "license": r["license"],
            "description": (r.get("description") or "")[:160], "created_at": r["created_at"], "pushed_at": r["pushed_at"],
            "sources": r["sources"], "in_portfolio": k in known,
        } for k, r in sorted(radar.items(), key=lambda kv: (-kv[1]["stars"], kv[0]))],
        "applied": applied,
        "decision_errors": decision_errors,
        "state": {"first_run": state["first_run"], "updated_at": state["updated_at"], "history": history[-14:]},
        "method": "فراداده عمومی GitHub (ستاره، مجوز، تاریخ، توضیح) → تطابق کلیدواژه‌ای با ۲۶ ایده → گیت ساخت سریع؛ امتیاز تطابق با امتیاز وزنی ۲۶ ایده هم‌مقیاس نیست و تا تأیید انسانی هیچ تغییری در سبد اعمال نمی‌شود.",
    }
    write_json(DATA / "radar.json", payload)
    # merge applied + decisions into dashboard data later (build_data.py)

    print(f"radar: {len(radar)} repos from {len(radar_sources)} queries | known in portfolio: {stats['known_in_radar']} | "
          f"new to portfolio: {len(candidates)} (new today: {new_visible}) | proposals: {len(proposals)} "
          f"(add {stats['add']}, replace {stats['replace']}) | seeds: {len(seeds)} | applied: {len(applied)}")
    for p in proposals:
        tgt = p["match"]
        rep = f" ⇄ {p['replace_repo']['name']} ({p['replace_repo']['stars']:,}★)" if p["replace_repo"] else ""
        print(f"  [{p['kind']:<7}] {p['full_name']:<38} {p['stars']:>7}★ {str(p['license']):<11} → {tgt['idea_title']} ({tgt['score']}){rep}  shared={','.join(tgt['shared'])}")
    for s in seeds:
        print(f"  [seed:{s['theme']}] {s['repos'][0]['full_name']} + {s['repos'][1]['full_name']}  ({'، '.join(s['shared_terms'])})")
    for e in decision_errors:
        print("  decision error:", e)


if __name__ == "__main__":
    main()
