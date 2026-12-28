#!/usr/bin/env python3
"""Generate research/report.md (Persian, cited research report) from research/data/dashboard.json.

The report is derived from the same dataset that powers the interactive dashboard, so the daily
GitHub radar run can regenerate both without hand-editing. Run after the Rust data pipeline:

    python scripts/build_report.py

Output: research/report.md
"""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "research" / "data" / "dashboard.json"
OUT = ROOT / "research" / "report.md"
SITE = "https://abnos5525.github.io/good-ideas/"
REPO = "https://github.com/abnos5525/good-ideas"

ROLE_LABELS = {
    "founder": "بنیان‌گذار",
    "skeptic": "شکاک",
    "engineer": "مهندس",
    "growth": "رشد",
    "investor": "سرمایه‌گذار",
}
TIER_LABELS = {"top7": "هفت‌گانه", "shortlist": "نیمه‌نهایی", "parked": "کنارگذاشته"}


FA_DIGITS = str.maketrans("0123456789", "۰۱۲۳۴۵۶۷۸۹")


def fa(v) -> str:
    """Persian digits for counts shown in prose (scores, URLs and code stay Latin)."""
    return str(v).translate(FA_DIGITS)


def cell(v) -> str:
    if v is None:
        return "—"
    s = str(v).replace("\r", " ").replace("\n", " ").strip()
    return s.replace("|", "\\|")


def table(headers: list[str], rows: list[list]) -> str:
    out = ["| " + " | ".join(headers) + " |", "|" + "|".join(["---"] * len(headers)) + "|"]
    for r in rows:
        out.append("| " + " | ".join(cell(x) for x in r) + " |")
    return "\n".join(out)


def link(url: str, label: str | None = None) -> str:
    return f"[{label or url}]({url})"


def bullets(items) -> str:
    return "\n".join(f"- {str(x).strip()}" for x in (items or []) if str(x).strip())


def source_links(ids, src_by_id) -> str:
    parts = []
    for sid in ids or []:
        s = src_by_id.get(sid)
        parts.append(f"[{sid}]({s['url']})" if s else sid)
    return " · ".join(parts)


def build(d: dict) -> str:
    meta = d["meta"]
    st = meta["stats"]
    ideas = d["ideas"]
    top7 = [i for i in ideas if i["tier"] == "top7"]
    rest = [i for i in ideas if i["tier"] != "top7"]
    src_by_id = {s["id"]: s for s in d["sources"]}
    radar = d.get("radar")
    L: list[str] = []
    add = L.append

    add(f"# {meta['title']} — گزارش پژوهشی")
    add("")
    add(f"> {meta['subtitle']}")
    add("")
    add(f"- **نسخه:** {meta['edition']}")
    add(f"- **تاریخ داده:** {meta['tool_date_label']} (`{meta['generated_at']}`)")
    add(f"- **داشبورد تعاملی (GitHub Pages):** {link(SITE)}")
    add(f"- **مخزن و روش بازتولید:** {link(REPO)}")
    fx = meta.get("fx", {})
    if isinstance(fx, dict):
        add(f"- **نرخ مبنای دلار:** {fx.get('range', '—')} ({fx.get('date', '')}) — {fx.get('note', '')}")
    else:
        add(f"- **نرخ مبنای دلار:** {fx}")
    add("- **ماهیت اعداد:** همه‌ی ارقام مالی «برآورد سناریویی» در میلیون تومان‌اند؛ داده‌ی واقعی درآمد یا حجم بازار ایران برای این ایده‌ها در دسترس نبود.")
    add("")

    # ---------------- executive summary ----------------
    add("## ۱. خلاصه‌ی اجرایی")
    add("")
    add(f"- **{fa(st['ideas'])} ایده** از ترکیب ۲ تا ۵ مخزن آماده بررسی شد؛ **{fa(st['top7'])} ایده** به انتخاب نهایی رسید، **{fa(st['shortlist'])} ایده** نیمه‌نهایی و **{fa(st['parked'])} ایده** کنار گذاشته شد.")
    add(f"- **{fa(st['gate_passed_scored'])} ایده از {fa(st['ideas'])}** از «گیت ساخت سریع» رد شدند (سبکی ساخت ≥ ۶، اجراپذیری ≥ ۷، سرعت درآمد ≥ ۶، ۲ تا ۵ مخزن)؛ هفت برنده‌ی نهایی علاوه بر این‌ها **MVP حداکثر ۸ هفته** هم دارند.")
    add(f"- میانگین امتیاز وزنی هفت‌گانه **{st['avg_top7_score']} از ۱۰۰** است؛ همه‌ی برنده‌ها روی رجیستری Rustyard با **{fa(st['registry_apps'])} اپلیکیشن راست** و **{fa(st['repos'])} مخزن** (با بررسی ستاره و مجوز) راستی‌آزمایی شدند.")
    add(f"- **{fa(st['sources'])} منبع** (از جمله خزش زنده‌ی GitHub و Rustyard) و **{fa(st['constraints'])} محدودیت ساختاری ایران** (پرداخت، تحریم، میزبانی، فیلترینگ، مجوز، داده، اعتماد) مستند شده است.")
    if radar:
        rs = radar["stats"]
        add(f"- **رادار روزانه‌ی GitHub (اجرای {radar['generated_at']}):** {fa(rs['radar_repos'])} مخزن راست اسکن شد؛ {fa(rs['new_to_portfolio'])} مخزن تازه بیرون از سبد ۲۶ ایده بود؛ {fa(rs['proposals'])} پیشنهاد ({fa(rs['add'])} افزودن، {fa(rs['replace'])} جایگزینی) از گیت رد شد و {fa(rs['seeds'])} بذر ایده‌ی تازه پیدا شد. هیچ پیشنهادی بدون تأیید انسانی اعمال نمی‌شود ({fa(rs['applied'])} اعمال‌شده).")
    add("")
    rows = []
    for i in top7:
        base = next((r for r in i["scenarios"]["rows"] if r["key"] == "base"), i["scenarios"]["rows"][0])
        rows.append([
            i["rank"], i["title"], i["sector"], i["score"], i["mvp"]["weeks"],
            len(i["repos"]), f"{base['year1Revenue']} (حاشیه {base['margin']}٪)",
        ])
    add(table(["رتبه", "ایده", "بخش", "امتیاز از ۱۰۰", "هفته تا MVP", "تعداد مخزن", "درآمد سال اول — سناریوی پایه (میلیون تومان)"], rows))
    add("")
    add("سه ایده‌ی اول برای شروع پیشنهاد می‌شوند: **صورت‌جلسه‌ی محرمانه** (B2B on-prem با فروش بنیان‌گذار)، **کارگاه تلگرام** (محصول خالق‌محور با توزیع تلگرامی) و **منشی مالی** (ابزار مالی خرد با پرداخت ماهانه). جزئیات، ریسک‌ها و نقشه‌ی ۳۰ روزه‌ی هر هفت ایده در بخش ۳ آمده است.")
    add("")

    # ---------------- method ----------------
    add("## ۲. روش، امتیازدهی و گیت ساخت سریع")
    add("")
    method = meta["method"]
    add("### گام‌های پژوهش")
    add("")
    add("\n".join(f"{n}. {step}" for n, step in enumerate(method.get("steps", []), start=1)))
    add("")
    add("### وزن معیارها (مجموع ۱۰۰)")
    add("")
    crit = {c["key"]: c for c in meta["criteria"]}
    wrows = []
    for k, w in sorted(meta["weights"].items(), key=lambda kv: -kv[1]):
        c = crit.get(k, {})
        wrows.append([c.get("label", k), w, c.get("hint", "")])
    add(table(["معیار", "وزن", "پرسش راهنما"], wrows))
    add("")
    add(f"**فرمول:** {method.get('scoring', '')}")
    add("")
    gates = method.get("gates", {})
    if gates:
        add(f"### {gates.get('title', 'گیت ساخت سریع')}")
        add("")
        add(gates.get("summary", ""))
        add("")
        add(table(["شناسه", "شرط", "توضیح"], [[g.get("id", ""), g.get("label", ""), g.get("detail", "")] for g in gates.get("items", [])]))
        add("")
        add(f"**قاعده‌ی اعمال:** {gates.get('rule', '')}")
        add("")

    # ---------------- top 7 deep dives ----------------
    add("## ۳. هفت ایده‌ی منتخب — کاوش عمیق")
    add("")
    for i in top7:
        add(f"### {i['rank']}. {i['title']} — امتیاز {i['score']} از ۱۰۰")
        add("")
        add(f"> {i.get('hook') or i.get('tagline', '')}")
        add("")
        add(f"**دسته:** {i['category']} · **بخش:** {i['sector']} · **مدل کسب‌وکار:** {i['businessModel']} · **تصمیم:** {i['decision']}")
        add("")
        add(f"**مخاطب:** {i.get('audienceDetail') or i.get('audience', '')}")
        add("")
        add("**مسئله:**")
        add("")
        add(bullets(i.get("problem") if isinstance(i.get("problem"), list) else [i.get("problem")]))
        add("")
        add(f"**شکاف و فرصت:** {i.get('gapDetail', '')}")
        add("")
        # repos
        add("**ترکیب مخازن (همه با ستاره و مجوز راستی‌آزمایی‌شده):**")
        add("")
        add(table(["مخزن", "ستاره", "مجوز", "نقش در محصول"], [
            [link(r["url"], r["name"]), r["stars"], r["license"], r["role"]] for r in i["repos"]
        ]))
        add("")
        notes = i.get("repoNotes", [])
        if notes:
            add("یادداشت ارزیابی مخازن:")
            add("")
            add("\n".join(f"- **{n['name']}:** {n['note']}" for n in notes))
            add("")
        # architecture
        arch = i.get("architecture", {})
        if isinstance(arch, dict):
            add("**معماری پیشنهادی:**")
            add("")
            add(arch.get("summary", ""))
            add("")
            flow = arch.get("dataFlow") or []
            if flow:
                add("جریان داده:")
                add("")
                add("\n".join(f"{n}. {x}" for n, x in enumerate(flow, start=1)))
                add("")
            if arch.get("hosting"):
                add(f"- **میزبانی:** {arch['hosting']}")
            if arch.get("licenseNotes"):
                add(f"- **یادداشت مجوز:** {arch['licenseNotes']}")
            add("")
        # pricing
        add("**مدل درآمد و قیمت‌گذاری:**")
        add("")
        add(i.get("revenueModelDetail", ""))
        add("")
        add(table(["طرح", "قیمت", "واحد", "برای چه کسی", "یادداشت"], [
            [p.get("plan", ""), p.get("price", ""), p.get("unit", ""), p.get("for", ""), p.get("note", "")] for p in i.get("pricing", [])
        ]))
        add("")
        # scenarios
        sc = i.get("scenarios", {})
        add("**سه سناریوی مالی (میلیون تومان در سال اول):**")
        add("")
        add(f"فرض‌ها: {sc.get('assumptions', '')}")
        add("")
        add(table(["سناریو", "مشتری فعال", "MRR خروج (ماه ۱۲)", "درآمد سال اول", "هزینه سال اول", "حاشیه", "توضیح"], [
            [r.get("label", ""), r.get("customers", ""), r.get("exitMrr", ""), r.get("year1Revenue", ""), r.get("year1Cost", ""), f"{r.get('margin', '')}٪", r.get("note", "")]
            for r in sc.get("rows", [])
        ]))
        add("")
        # mvp
        mvp = i.get("mvp", {})
        add(f"**MVP ({mvp.get('weeks', '—')} هفته):**")
        add("")
        add(bullets(mvp.get("scope")))
        add("")
        if mvp.get("notNow"):
            add("عمداً در نسخه‌ی اول نیست:")
            add("")
            add(bullets(mvp.get("notNow")))
            add("")
        # acquisition + viral
        add("**جذب مشتری:**")
        add("")
        add(bullets(i.get("acquisition")))
        add("")
        add(f"**حلقه‌ی ویروسی:** {i.get('viralLoop', '')}")
        add("")
        # competitors
        comps = i.get("competitors", [])
        if comps:
            add("**رقبا و جایگزین‌ها:**")
            add("")
            add(table(["رقیب", "یادداشت", "منبع"], [
                [f"[{c.get('name', '')}]({c.get('url', '')})" if c.get("url") else c.get("name", ""), c.get("note", ""), c.get("source", "")]
                for c in comps
            ]))
            add("")
        # risks
        add("**ریسک‌ها و کاهش آن‌ها:**")
        add("")
        add(table(["ریسک", "شدت", "راه کاهش"], [[r.get("risk", ""), r.get("severity", ""), r.get("mitigation", "")] for r in i.get("risks", [])]))
        add("")
        # plan 30
        add("**نقشه‌ی ۳۰ روزه:**")
        add("")
        add(table(["هفته", "تمرکز", "کارها", "KPI هفته"], [
            [f"هفته {p.get('week', '')}", p.get("title", ""), "؛ ".join(p.get("items", [])), p.get("kpi", "")] for p in i.get("plan30", [])
        ]))
        add("")
        add("**شاخص‌های کلیدی موفقیت:**")
        add("")
        add(table(["شاخص", "هدف"], [[k.get("label", ""), k.get("target", "")] for k in i.get("kpis", [])]))
        add("")
        add(f"**سطح اعتماد:** {i.get('confidence', '')}")
        add("")
        add(f"**منابع این ایده:** {source_links(i.get('sources'), src_by_id)}")
        add("")
        if i.get("radarApplied"):
            add("**تغییرات اعمال‌شده توسط رادار (تأیید انسانی):** " + "؛ ".join(
                f"{a.get('kind')} `{a.get('repo')}` در {a.get('date')}" + (f" به‌جای {a.get('replaces')}" if a.get("replaces") else "")
                for a in i["radarApplied"]))
            add("")

    # ---------------- shortlist + parked ----------------
    add("## ۴. نیمه‌نهایی‌ها، کنارگذاشته‌ها و گیت ساخت سریع")
    add("")
    add("ایده‌های زیر وارد هفت‌گانه نشدند: یا امتیاز وزنی کمتری داشتند یا از گیت ساخت سریع رد نشدند. ستون «گیت» دلیل دقیق را نشان می‌دهد.")
    add("")
    add(table(["رتبه", "ایده", "وضعیت", "بخش", "امتیاز", "گیت ساخت سریع", "دلیل / شرط ردشده"], [
        [
            i["rank"], i["title"], TIER_LABELS.get(i["tier"], i["tier"]), i["sector"], i["score"],
            "✓ رد شد" if i.get("gate", {}).get("passed") else "× نمره نیاورد",
            "؛ ".join(c["detail"] for c in i.get("gate", {}).get("checks", []) if not c["ok"]) or "همه‌ی شرط‌ها برقرار است",
        ] for i in rest
    ]))
    add("")
    shortlist = [i for i in rest if i["tier"] == "shortlist"]
    if shortlist:
        add("### داوری پنج‌نقشی نیمه‌نهایی‌ها")
        add("")
        for i in shortlist:
            add(f"**{i['rank']}. {i['title']} — {i['score']}** · {i['tagline']}")
            add("")
            add("\n".join(f"- **{ROLE_LABELS.get(role, role)}:** {txt}" for role, txt in i.get("verdicts", {}).items()))
            add("")
            add(f"- **ترکیب مخازن:** " + "، ".join(f"[{r['name']}]({r['url']}) ({r['stars']}★، {r['license']})" for r in i["repos"]))
            add(f"- **مدل درآمد:** {i.get('businessModel', '')}")
            add("")

    # ---------------- radar ----------------
    if radar:
        rs = radar["stats"]
        add("## ۵. رادار روزانه‌ی GitHub")
        add("")
        add(f"اجرای `{radar['generated_at']}` — {radar.get('method', '')}")
        add("")
        add(f"- **مخازن اسکن‌شده:** {fa(rs['radar_repos'])} (یکتای راست) · **در حافظه‌ی رادار:** {fa(rs['tracked'])} · **روزهای ثبت‌شده:** {fa(rs['days_tracked'])}")
        add(f"- **تازه برای سبد ۲۶ ایده:** {fa(rs['new_to_portfolio'])} · **تازه امروز:** {fa(rs['new_today'])} · **از مخازن فعلی دوباره دیده شد:** {fa(rs['known_in_radar'])}")
        add(f"- **پیشنهاد ردشده از گیت:** {fa(rs['proposals'])} ({fa(rs['add'])} افزودن، {fa(rs['replace'])} جایگزینی) · **بذر ایده‌ی تازه:** {fa(rs['seeds'])} · **اعمال‌شده با تأیید انسان:** {fa(rs['applied'])}")
        add(f"- **ردشده از گیت:** {fa(rs['gate_failed'])} · **بدون تطابق با ۲۶ ایده:** {fa(rs['unmatched'])} · **مجوز نامشخص یا غیرآزاد:** {fa(rs['license_unknown'])}")
        add("")
        add("**پرس‌وجوهای امروز (GitHub Search API، فقط مخازن راست):**")
        add("")
        add(table(["کوئری", "پوشش", "عبارت جست‌وجو", "وضعیت", "کل نتیجه", "بازخوانی"], [
            [q.get("label", q.get("name", "")), q.get("scope", ""), f"`{q.get('query', '')}`",
             "موفق" if q.get("ok") else f"ناموفق ({q.get('status', '')})", q.get("total_count", "—"), q.get("returned", "—")]
            for q in radar.get("queries", [])
        ]))
        add("")
        props = radar.get("proposals", [])
        if props:
            add("**پیشنهادهای در انتظار تأیید انسانی:**")
            add("")
            add(table(["مخزن", "ستاره", "مجوز", "نوع", "ایده‌ی هدف", "جایگزین", "امتیاز تطابق*", "کلمات مشترک"], [
                [
                    link(p["url"], p["full_name"]), p["stars"], p.get("license", "—"),
                    "افزودن" if p["kind"] == "add" else "جایگزینی",
                    p["match"]["idea_title"], (p.get("replace_repo") or {}).get("name", "—"),
                    p["match"]["score"], "، ".join(p["match"].get("shared", [])),
                ] for p in props
            ]))
            add("")
            add("\\* امتیاز تطابق کلیدواژه‌ای (۰ تا ۱۰۰) فقط برای رتبه‌بندی نامزدهاست و با امتیاز وزنی ۲۶ ایده هم‌مقیاس نیست.")
            add("")
            add("دلیل هر پیشنهاد:")
            add("")
            for p in props:
                add(f"- **{p['full_name']} → {p['match']['idea_title']}:** {p['reason']} _(وضعیت تصمیم: `{p.get('decision', 'pending')}`)_")
            add("")
        else:
            add("امروز هیچ نامزدی همه‌ی شرط‌های گیت را با هم نداشت.")
            add("")
        applied = radar.get("applied") or []
        if applied:
            add("**اعمال‌شده با تأیید صریح انسان:**")
            add("")
            add("\n".join(
                f"- `{a.get('kind')}` `{a.get('repo', {}).get('name')}` → ایده‌ی `{a.get('target_idea')}`" +
                (f" (جایگزین `{a.get('replace_repo')}`)" if a.get("replace_repo") else "") +
                f" — {a.get('approved_at', '')} — {a.get('note', '')}"
                for a in applied))
            add("")
        if radar.get("decision_errors"):
            add("**خطاهای تصمیم‌های ردشده:**")
            add("")
            add(bullets(radar["decision_errors"]))
            add("")
        seeds = radar.get("seeds", [])
        if seeds:
            add("**بذر ایده‌های تازه (جفت مخازن هم‌تم بدون تطابق با ۲۶ ایده؛ بدون امتیاز وزنی):**")
            add("")
            for s in seeds:
                repos = " + ".join(f"[{r['name']}]({r['url']}) ({r['stars']}★، {r.get('license', '—')})" for r in s["repos"])
                add(f"- **{s['label']}:** {repos} — {s.get('reason', '')}")
            add("")
        recent = radar.get("recent", [])
        if recent:
            add("**نمونه‌ی پشت دروازه مانده‌ها (چرا پیشنهاد نشدند):**")
            add("")
            add(table(["مخزن", "ستاره", "مجوز", "دلیل رد / عدم پیشنهاد"], [
                [link(c["url"], c["full_name"]), c["stars"], c.get("license") or "نامشخص",
                 "؛ ".join(c.get("failed_labels", [])) or "سهمیه‌ی دو پیشنهاد برای این ایده پر بود یا نامزد پایین‌تری بود"]
                for c in recent[:10]
            ]))
            add("")
        pol = radar.get("policy", {})
        add("**سیاست رادار:**")
        add("")
        add(f"- آستانه‌ی امتیاز تطابق: {pol.get('match_threshold')} · حداقل ستاره: {pol.get('min_stars')} · حداکثر عمر مخزن: {pol.get('max_created_days')} روز · حداکثر فاصله‌ی آخرین تغییر: {pol.get('max_pushed_days')} روز · حداکثر مخزن در هر ایده: {pol.get('max_repos_per_idea')}")
        add(f"- مجوزهای مجاز: {', '.join(pol.get('permissive_licenses', []))}")
        add("- افزودن یا جایگزینی فقط با ثبت تصمیم `approve` در `research/data/radar_decisions.json` و سپس اجرای `cargo run -p capital-pipeline -- radar` و `cargo run -p capital-pipeline -- build` اعمال می‌شود؛ همه‌ی موارد دیگر فقط پیشنهاد می‌مانند.")
        hist = (radar.get("state") or {}).get("history", [])
        if hist:
            add("")
            add("**تاریخچه‌ی ثبت‌شده:**")
            add("")
            add(table(["تاریخ", "مخزن اسکن‌شده", "تازه برای سبد", "تازه امروز", "پیشنهاد", "مجموع ستاره"], [
                [h.get("date", ""), h.get("radar_repos", ""), h.get("new_to_portfolio", ""), h.get("new_today", ""), h.get("proposals", ""), h.get("stars_total", "")]
                for h in hist
            ]))
            add("")

    # ---------------- limitations + crawl ----------------
    add("## ۶. محدودیت‌ها، صداقت داده و خزش")
    add("")
    add(bullets(method.get("limitations")))
    add("")
    crawl = meta.get("crawl")
    if crawl:
        add(f"**خزش زنده ({crawl.get('crawler', '')}):** شروع `{crawl.get('started_at', '')}`، پایان `{crawl.get('finished_at', '')}`، تأخیر بین درخواست‌ها {crawl.get('delay_ms', '')} میلی‌ثانیه، احراز هویت GitHub: `{crawl.get('github_auth', '')}`، robots-aware: `{crawl.get('robots_aware')}`.")
        add("")
        add(table(["منبع", "وضعیت", "HTTP", "تعداد/توضیح", "SHA-256 (۱۲ رقم اول)"], [
            [c.get("name", ""), "موفق" if c.get("ok") else (c.get("status") or "خطا"), c.get("http_status", "—"),
             c.get("items") if c.get("items") is not None else (c.get("error") or c.get("status") or "—"),
             (c.get("sha256") or "—")[:12]]
            for c in crawl.get("sources", [])
        ]))
        add("")
    reg = meta.get("registry")
    if reg:
        add(f"**رجیستری Rustyard ({reg.get('generated_at', '')}):** {reg.get('apps')} اپلیکیشن، {reg.get('verified_build')} ساخت تأییدشده، {reg.get('rust_only_or_mostly')} اپ کاملاً یا عمدتاً راست. توزیع مجوزها: " +
            "، ".join(f"{x['key']} {x['count']}" for x in reg.get("top_licenses", [])) + ".")
        add("")
    add("**محدودیت‌های ساختاری ایران که در طراحی لحاظ شدند:**")
    add("")
    add(table(["شناسه", "محدودیت", "سطح", "خلاصه", "پیامد طراحی", "منابع"], [
        [c["id"], c["title"], c.get("level", ""), c.get("summary", ""), c.get("implication", ""), ", ".join(c.get("sources", []))]
        for c in d.get("constraints", [])
    ]))
    add("")

    # ---------------- sources ----------------
    add(f"## ۷. منابع ({len(d['sources'])} منبع)")
    add("")
    add(table(["شناسه", "عنوان", "ناشر", "نوع", "اعتماد", "تاریخ دریافت", "لینک", "شاهد/ادعا"], [
        [s["id"], s["title"], s["publisher"], s.get("kind", ""), s.get("confidence", ""), s.get("retrieved", ""), link(s["url"], "لینک"), s.get("claim", "")]
        for s in d["sources"]
    ]))
    add("")

    # ---------------- reproduce ----------------
    add("## ۸. بازتولید و به‌روزرسانی")
    add("")
    add("```bash")
    add("# ۱) خزش زنده (نیاز به اجرا از پوشه‌ی crawler؛ در GitHub Actions با GITHUB_TOKEN)")
    add("cd crawler && cargo run --release && cd ..")
    add("# ۲) رادار: مقایسه‌ی مخازن تازه با ۲۶ ایده، ساخت پیشنهادها و بذرها")
    add("cargo run -p capital-pipeline -- radar")
    add("# ۳) اعتبارسنجی و ساخت داده‌ی داشبورد (گیت ساخت سریع + اعمال تأییدهای رادار)")
    add("cargo run -p capital-pipeline -- build")
    add("# ۴) گزارش، تست‌ها و خروجی استاتیک GitHub Pages")
    add("python scripts/build_report.py")
    add("cargo test --manifest-path app/Cargo.toml")
    add("python scripts/export_site.py --base /good-ideas/")
    add("```")
    add("")
    add("گردش کار روزانه در `.github/workflows/daily.yml` همین مراحل را هر روز اجرا می‌کند، داده‌های به‌روزشده را در `research/data/` کامیت می‌کند و سایت استاتیک را روی GitHub Pages منتشر می‌کند.")
    add("")
    add("> این گزارش به‌صورت خودکار از `research/data/dashboard.json` با `scripts/build_report.py` ساخته می‌شود؛ محتوای ایده‌ها در `pipeline/content.json` و قواعد رادار در `pipeline/radar_rules.json` نگهداری می‌شوند.")
    add("")
    return "\n".join(L)


def main() -> None:
    if not DATA.exists():
        raise SystemExit("dashboard.json not found; run `cargo run -p capital-pipeline -- build` first")
    d = json.loads(DATA.read_text(encoding="utf-8"))
    md = build(d)
    OUT.write_text(md, encoding="utf-8", newline="\n")
    print(f"report: {OUT.relative_to(ROOT)} | {len(md.splitlines())} lines | {len(md.encode('utf-8')) // 1024} KB | generated_at {d['meta']['generated_at']}")


if __name__ == "__main__":
    main()
