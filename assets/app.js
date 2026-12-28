/* ==========================================================================
   دفتر سرمایه ۲۰۲۷ — منطق داشبورد (وانیلا JS، بدون وابستگی)
   داده از /api/dashboard؛ خروجی‌ها با HTML امن و SVG دست‌ساز رندر می‌شوند.
   ========================================================================== */
(function () {
  'use strict';

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const ESC = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
  const esc = (v) => String(v == null ? '' : v).replace(/[&<>"']/g, (c) => ESC[c]);
  const norm = (s) => String(s == null ? '' : s).toLowerCase()
    .replace(/[يى]/g, 'ی').replace(/ك/g, 'ک').replace(/[أإآ]/g, 'ا')
    .replace(/[\u200c\u200e\u200f\u064b-\u065f\u0670]/g, '').replace(/\s+/g, ' ').trim();

  function faNum(n, opts) {
    try { return new Intl.NumberFormat('fa-IR', opts || {}).format(n); }
    catch (e) { return String(n); }
  }
  const faInt = (n) => faNum(n, { maximumFractionDigits: 0 });
  const faDec = (n) => faNum(n, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const faPct = (n) => faInt(n) + '٪';
  function faStars(n) {
    return n >= 1000 ? faNum(n / 1000, { maximumFractionDigits: 1 }) + ' هزار' : faInt(n);
  }
  function faDate(iso) {
    try {
      return new Intl.DateTimeFormat('fa-IR', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' })
        .format(new Date(String(iso).slice(0, 10) + 'T00:00:00Z'));
    } catch (e) { return iso; }
  }
  const safeUrl = (u) => (/^https?:\/\//i.test(String(u || '')) ? u : '#');

  const TIER_LABEL = { top7: 'هفت‌گانه', shortlist: 'نیمه‌نهایی', parked: 'کنارگذاشته' };
  const TIER_BADGE = { top7: 'badge-lime', shortlist: 'badge-sky', parked: 'badge-muted' };
  const ROLE_LABEL = { founder: 'بنیان‌گذار', skeptic: 'شکاک', engineer: 'مهندس', growth: 'رشد', investor: 'سرمایه‌گذار' };
  const SEV_CLASS = { 'بحرانی': 'critical', 'بالا': 'high', 'متوسط': 'medium', 'پایین': 'low' };
  const KIND_CLASS = {
    'داده': 'data', 'مخزن': 'repo', 'رقیب': 'rival', 'محدودیت': 'limit', 'تحریم': 'sanction',
    'نرخ ارز': 'fx', 'قانونی': 'law', 'بازار': 'market', 'روش': 'method',
  };
  const ACCENTS = ['lime', 'coral', 'sky', 'lime', 'amber', 'coral', 'sky'];

  const state = {
    data: null, meta: null, ideas: [], top7: [], byId: new Map(), sources: new Map(), radar: null,
    filters: { search: '', sector: 'all', tier: 'all', sort: 'rank' },
    radarId: 'meetmind', econMetric: 'year1Revenue', sheetId: null, sheetTrigger: null, sheetTimer: null,
    toastTimer: null, revealObserver: null, spyObserver: null, staticMode: false,
  };

  const dom = {};
  function cacheDom() {
    [
      'heroRing', 'ticketCategory', 'ticketTitle', 'ticketTagline', 'ticketTags', 'ticketScore', 'ticketSpeed', 'ticketRevenue', 'liveDate',
      'ticketComp', 'tickerTrack', 'heroStats', 'barChart', 'scatterChart', 'radarSelect', 'radarChart', 'insightsList',
      'top7Grid', 'econMetric', 'economicsChart', 'econFoot', 'matrixSearch', 'sectorFilters', 'tierFilters', 'matrixSort',
      'matrixCount', 'matrixHead', 'matrixBody', 'matrixEmpty', 'clearFilters', 'constraintsGrid', 'methodSteps', 'crawlMeta',
      'crawlList', 'weightsList', 'methodNote', 'limitsList', 'sourceSearch', 'sourcesCount', 'sourcesList', 'sheetBackdrop',
      'ideaSheet', 'sheetInner', 'toast', 'printBtn', 'main', 'gateBar', 'radarWrap', 'radarStats', 'radarMeta', 'radarQueries',
      'radarApplied', 'radarProposals', 'radarRecent', 'radarRecentMeta', 'radarSeeds', 'radarAiIdeas', 'radarAiMeta', 'radarHistory', 'radarHistoryMeta', 'radarMethod',
    ].forEach((id) => { dom[id] = document.getElementById(id); });
  }

  /* ======================================================================
     HERO, TICKER
     ====================================================================== */
  function renderHero() {
    const top = state.top7[0];
    if (!top) return;
    dom.ticketCategory.textContent = top.category;
    dom.ticketTitle.textContent = top.title;
    dom.ticketTagline.textContent = top.tagline;
    dom.ticketTags.innerHTML = top.repos.map((r) => '<span class="tag">' + esc(r.name) + '</span>').join('');
    dom.ticketScore.textContent = faDec(top.score);
    dom.ticketSpeed.textContent = faInt(top.scores.speed) + ' از ۱۰';
    dom.ticketRevenue.textContent = faInt(top.scores.revenue) + ' از ۱۰';
    dom.ticketComp.textContent = faInt(top.scores.competition) + ' از ۱۰';
    const C = 326.73;
    dom.heroRing.style.strokeDashoffset = String(C * (1 - top.score / 100));
    $$('[data-stat]', dom.heroStats).forEach((el) => {
      const k = el.getAttribute('data-stat');
      const v = state.meta.stats[k];
      if (v != null) el.textContent = faInt(v);
    });
  }

  function renderTicker() {
    const reg = state.meta.registry || {};
    const lic = (reg.top_licenses || [])[0];
    const items = [
      faInt(reg.apps || 712) + ' اپلیکیشن راست در رجیستری Rustyard',
      faInt(state.meta.stats.ideas) + ' ایده در سه لایه؛ ' + faInt(state.meta.stats.top7) + ' برنده نهایی',
      'دلار آزاد ≈ ' + faNum(state.meta.fx.usd_toman) + ' تومان · ثبت ' + state.meta.fx.date,
      faInt(reg.verified_build || 527) + ' ساخت تأییدشده در رجیستری',
      (lic ? faInt(lic.count) + ' اپ با مجوز ' + lic.key : 'MIT، Apache، GPL و AGPL') + '؛ تنوع مجوزها',
      faInt(state.meta.stats.repos) + ' مخزن ترکیب‌شده؛ ' + faInt(state.meta.stats.sources) + ' منبع ثبت‌شده',
      faInt(state.meta.stats.constraints) + ' دیوار واقعیت ایران ۱۴۰۵',
      'هزینه‌ها تومانی، درآمدها ریالی، اجرا با تیم یک‌نفره',
    ];
    const half = items.map((t) => '<span class="ticker-item">' + esc(t) + '</span>').join('');
    dom.tickerTrack.innerHTML = half + half;
  }

  /* ======================================================================
     CHARTS: BAR / SCATTER / RADAR / INSIGHTS
     ====================================================================== */
  function renderBar() {
    const rows = state.ideas.slice(0, 10);
    dom.barChart.innerHTML = rows.map((i) => (
      '<button type="button" class="bar-row tier-' + esc(i.tier) + '" data-open-idea="' + esc(i.id) + '" aria-label="بازکردن پرونده ' + esc(i.title) + '">' +
        '<span class="bar-rank">' + faInt(i.rank) + '</span>' +
        '<span class="bar-name"><strong>' + esc(i.title) + '</strong><small>' + esc(i.sector) + ' · ' + esc(TIER_LABEL[i.tier]) + '</small></span>' +
        '<span class="bar-track" aria-hidden="true"><span class="bar-fill" style="width:' + (i.score) + '%"></span></span>' +
        '<span class="bar-val">' + faDec(i.score) + '</span>' +
      '</button>'
    )).join('');
  }

  function renderScatter() {
    const W = 520, H = 372, L = 46, R = 16, T = 22, B = 50;
    const pw = W - L - R, ph = H - T - B;
    const sx = (v) => L + ((v - 1) / 9) * pw;
    const sy = (v) => T + (1 - (v - 1) / 9) * ph;
    let s = '';
    // grid
    for (let t = 1; t <= 10; t++) {
      const major = t % 2 === 0;
      s += '<line x1="' + sx(t).toFixed(1) + '" y1="' + T + '" x2="' + sx(t).toFixed(1) + '" y2="' + (T + ph) + '" class="grid-line" opacity="' + (major ? '0.85' : '0.4') + '"/>';
      s += '<line x1="' + L + '" y1="' + sy(t).toFixed(1) + '" x2="' + (L + pw) + '" y2="' + sy(t).toFixed(1) + '" class="grid-line" opacity="' + (major ? '0.85' : '0.4') + '"/>';
      if (major) {
        s += '<text x="' + sx(t).toFixed(1) + '" y="' + (T + ph + 19) + '" text-anchor="middle" class="tick">' + faInt(t) + '</text>';
        s += '<text x="' + (L - 9) + '" y="' + (sy(t) + 4).toFixed(1) + '" text-anchor="end" class="tick">' + faInt(t) + '</text>';
      }
    }
    s += '<line x1="' + L + '" y1="' + (T + ph) + '" x2="' + (L + pw) + '" y2="' + (T + ph) + '" class="axis-line"/>';
    s += '<line x1="' + L + '" y1="' + T + '" x2="' + L + '" y2="' + (T + ph) + '" class="axis-line"/>';
    s += '<text x="' + (L + pw / 2) + '" y="' + (H - 10) + '" text-anchor="middle" class="axis-title">سرعت رسیدن به اولین درآمد (۱ تا ۱۰) ←</text>';
    s += '<text x="14" y="' + (T + ph / 2) + '" text-anchor="middle" class="axis-title" transform="rotate(-90 14 ' + (T + ph / 2) + ')">پتانسیل درآمد (۱ تا ۱۰) ←</text>';

    const hash = (str) => { let h = 0; for (let k = 0; k < str.length; k++) h = (h * 31 + str.charCodeAt(k)) >>> 0; return h; };
    const ordered = state.ideas.slice().sort((a, b) => {
      const at = a.tier === 'top7' ? 1 : 0, bt = b.tier === 'top7' ? 1 : 0;
      return at - bt || a.weightedRaw - b.weightedRaw;
    });
    ordered.forEach((idea) => {
      const h = hash(idea.id);
      const jx = ((h % 7) - 3) * 1.6;
      const jy = (((h >>> 3) % 7) - 3) * 1.6;
      const rawX = sx(idea.scores.speed) + jx;
      const rawY = sy(idea.scores.revenue) + jy;
      const x = Math.max(L + 16, Math.min(L + pw - 16, rawX));
      const y = Math.max(T + 16, Math.min(T + ph - 16, rawY));
      const r = 8 + (idea.score - 50) * 0.32;
      const isTop = idea.tier === 'top7';
      const title = esc(idea.title) + ' — ' + esc(idea.sector) + ' · امتیاز ' + faDec(idea.score) + ' · درآمد ' + faInt(idea.scores.revenue) + ' از ۱۰ · سرعت ' + faInt(idea.scores.speed) + ' از ۱۰';
      s += '<g class="bubble" role="button" tabindex="0" data-open-idea="' + esc(idea.id) + '" aria-label="' + title + '">' +
        '<title>' + title + '</title>' +
        '<circle cx="' + x.toFixed(1) + '" cy="' + y.toFixed(1) + '" r="' + r.toFixed(1) + '" fill="' + (isTop ? 'rgba(212,255,79,0.9)' : 'rgba(161,157,148,0.32)') + '" stroke="' + (isTop ? '#0b0c0e' : 'rgba(243,239,228,0.22)') + '" stroke-width="' + (isTop ? '1.6' : '1') + '"/>' +
        (isTop ? '<text x="' + x.toFixed(1) + '" y="' + (y + 4).toFixed(1) + '" text-anchor="middle" fill="#15130f" font-size="11" font-weight="800" pointer-events="none">' + faInt(idea.rank) + '</text>' : '') +
      '</g>';
    });
    const keys = state.top7.map((i) => (
      '<button type="button" class="scatter-key" data-open-idea="' + esc(i.id) + '"><i>' + faInt(i.rank) + '</i><span>' + esc(i.title) + '</span></button>'
    )).join('');
    dom.scatterChart.setAttribute('role', 'group');
    dom.scatterChart.setAttribute('aria-label', 'نمودار حبابی سرعت در برابر درآمد؛ انتخاب هر حباب پرونده را باز می‌کند');
    dom.scatterChart.innerHTML = '<svg class="scatter" viewBox="0 0 ' + W + ' ' + H + '" role="img" aria-hidden="true">' + s + '</svg>' +
      '<div class="scatter-legend" aria-label="راهنمای شماره حباب‌های هفت‌گانه">' + keys + '</div>';
  }

  function renderRadar() {
    const crit = state.meta.criteria;
    const selected = state.byId.get(state.radarId) || state.top7[0];
    const n = crit.length, cx = 230, cy = 190, R = 114, LR = 145;
    const ang = (i) => (-90 + (360 / n) * i) * Math.PI / 180;
    const pt = (i, ratio) => [cx + Math.cos(ang(i)) * R * ratio, cy + Math.sin(ang(i)) * R * ratio];
    const poly = (vals) => vals.map((v, i) => pt(i, v / 10).map((x) => x.toFixed(1)).join(',')).join(' ');
    const avg = crit.map((c) => state.top7.reduce((a, i) => a + i.scores[c.key], 0) / state.top7.length);
    let s = '<svg class="radar" viewBox="0 0 460 392" role="img" aria-label="نمودار رادار ده معیار برای ' + esc(selected.title) + ' در برابر میانگین هفت‌گانه">';
    [0.2, 0.4, 0.6, 0.8, 1].forEach((ratio) => {
      const p = crit.map((c, i) => pt(i, ratio).map((x) => x.toFixed(1)).join(',')).join(' ');
      s += '<polygon points="' + p + '" class="ring"/>';
    });
    crit.forEach((c, i) => {
      const [x, y] = pt(i, 1);
      s += '<line x1="' + cx + '" y1="' + cy + '" x2="' + x.toFixed(1) + '" y2="' + y.toFixed(1) + '" class="axis"/>';
      const lx = cx + Math.cos(ang(i)) * LR, ly = cy + Math.sin(ang(i)) * LR;
      const anchor = Math.abs(Math.cos(ang(i))) < 0.12 ? 'middle' : (Math.cos(ang(i)) > 0 ? 'start' : 'end');
      s += '<text x="' + lx.toFixed(1) + '" y="' + (ly + 4).toFixed(1) + '" text-anchor="' + anchor + '" class="axis-label">' + esc(c.short) + '</text>';
    });
    s += '<polygon points="' + poly(avg) + '" class="shape-avg"/>';
    s += '<polygon points="' + poly(crit.map((c) => selected.scores[c.key])) + '" class="shape-sel"/>';
    crit.forEach((c, i) => {
      const [x, y] = pt(i, selected.scores[c.key] / 10);
      s += '<circle cx="' + x.toFixed(1) + '" cy="' + y.toFixed(1) + '" r="2.8" class="vertex"/>';
    });
    s += '</svg>';
    const legend = '<div class="radar-legend"><span><i class="dot dot-lime"></i>' + esc(selected.title) + ' · ' + faDec(selected.score) + '</span><span><i class="dot dot-coral"></i>میانگین هفت‌گانه</span></div>';
    dom.radarChart.innerHTML = legend + s;
  }

  function renderInsights() {
    const top = state.ideas[0];
    const speed10 = state.ideas.filter((i) => i.scores.speed === 10);
    const topSpeed = speed10.filter((i) => i.tier === 'top7');
    const avg = (arr, key) => arr.reduce((a, i) => a + i.scores[key], 0) / arr.length;
    const compTop = avg(state.top7, 'competition'), compAll = avg(state.ideas, 'competition');
    const use = new Map();
    state.ideas.forEach((i) => i.repos.forEach((r) => use.set(r.name, (use.get(r.name) || 0) + 1)));
    const topRepo = Array.from(use.entries()).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0];
    const parked = state.ideas.filter((i) => i.tier === 'parked');
    const bestParked = parked[0];
    const topRev = state.ideas.filter((i) => i.scores.revenue === 10);
    const cutoffTop = state.top7[state.top7.length - 1];
    const items = [
      '<strong>' + esc(top.title) + '</strong> با امتیاز وزنی ' + faDec(top.score) + ' صدرنشین است؛ بالاترین نمره‌ها را در «پتانسیل درآمد» (' + faInt(top.scores.revenue) + ') و «تقاضا» (' + faInt(top.scores.demand) + ') گرفته است. خط قرمز ورود به هفت‌گانه: <em>' + faDec(cutoffTop.score) + '</em>.',
      faInt(speed10.length) + ' ایده نمره کامل ۱۰ در «سرعت رسیدن به اولین درآمد» دارند: ' + speed10.map((i) => '<strong>' + esc(i.title) + '</strong>').join('، ') + '. از این میان ' + faInt(topSpeed.length) + ' ایده در هفت‌گانه‌اند؛ دو ایده دیگر برای جریان نقدی سریع‌اند، نه برند اصلی.',
      'میانگین «خلأ رقابتی» هفت‌گانه <strong>' + faDec(compTop) + '</strong> در برابر <strong>' + faDec(compAll) + '</strong> کل ۲۶ ایده است: هفت‌گانه در بازارهای واقعی‌تر و شلوغ‌تر بازی می‌کند، چون تقاضای اثبات‌شده مهم‌تر از خلأ خیالی است.',
      'در ۲۶ ترکیب، <strong>' + esc(topRepo[0]) + '</strong> ' + faInt(topRepo[1]) + ' بار تکرار شده است؛ پرتکرارترین قطعه‌ی لِگو. ' + faInt(state.meta.stats.repos) + ' مخزن متمایز در کل سبد به کار رفته و هیچ ایده‌ای بیش از ۵ مخزن ندارد.',
      (topRev.length === 1 ? 'تنها ایده با نمره کامل درآمد ۱۰، <strong>' + esc(topRev[0].title) + '</strong> است' : 'بالاترین سقف درآمدی در هفت‌گانه') + '؛ اما فروش سازمانی کند است. ' + faInt(parked.length) + ' ایده کنار گذاشته شد و بالاترین امتیاز میان آن‌ها <strong>' + esc(bestParked.title) + '</strong> (' + faDec(bestParked.score) + ') است—مرز انتخاب، نه بی‌ارزش‌بودن.',
    ];
    dom.insightsList.innerHTML = items.map((html, idx) => (
      '<li><span class="insight-num">' + faInt(idx + 1).padStart(2, '۰') + '</span><p>' + html + '</p></li>'
    )).join('');
  }

  /* ======================================================================
     TOP 7 CARDS
     ====================================================================== */
  function renderTop7() {
    dom.top7Grid.innerHTML = state.top7.map((i, idx) => {
      const accent = ACCENTS[idx % ACCENTS.length];
      const pills = i.repos.slice(0, 3).map((r) => '<span class="repo-pill">' + esc(r.name) + '</span>').join('') +
        (i.repos.length > 3 ? '<span class="repo-pill more">+' + faInt(i.repos.length - 3) + ' مخزن</span>' : '');
      return '<article class="idea-card accent-' + accent + '" role="button" tabindex="0" data-open-idea="' + esc(i.id) + '" aria-label="بازکردن پرونده ' + esc(i.title) + '، امتیاز ' + faDec(i.score) + ' از ۱۰۰">' +
        '<div class="card-top"><span class="card-rank" aria-hidden="true">' + faInt(i.rank).padStart(2, '۰') + '</span>' +
        '<span class="card-score"><strong>' + faDec(i.score) + '</strong><small>امتیاز از ۱۰۰</small></span></div>' +
        '<p class="card-kicker">' + esc(i.category) + '</p>' +
        '<h3 class="card-title">' + esc(i.title) + '</h3>' +
        '<p class="card-tagline">' + esc(i.tagline) + '</p>' +
        '<div class="card-metrics">' +
          '<div><span>سرعت درآمد</span><strong>' + faInt(i.scores.speed) + ' از ۱۰</strong></div>' +
          '<div><span>پتانسیل درآمد</span><strong>' + faInt(i.scores.revenue) + ' از ۱۰</strong></div>' +
          '<div><span>خلأ رقابتی</span><strong>' + faInt(i.scores.competition) + ' از ۱۰</strong></div>' +
        '</div>' +
        '<div class="card-repos">' + pills + '</div>' +
        '<div class="card-foot"><span class="card-model">' + esc(i.businessModel) + '</span>' +
        '<span class="card-open">پرونده کامل <span aria-hidden="true">←</span></span></div>' +
      '</article>';
    }).join('');
  }

  /* ======================================================================
     ECONOMICS
     ====================================================================== */
  const ECON_METRICS = {
    year1Revenue: {
      label: 'درآمد سال اول', unit: 'میلیون تومان', max: null,
      val: (r) => r.year1Revenue, fmt: (v) => faInt(v),
    },
    exitMrr: {
      label: 'MRR پایان سال', unit: 'میلیون تومان در ماه', max: null,
      val: (r) => r.exitMrr, fmt: (v) => faInt(v),
    },
    margin: {
      label: 'حاشیه سود', unit: 'درصد', max: 100,
      val: (r) => r.margin, fmt: (v) => faPct(v),
    },
  };
  function renderEconomics() {
    const metric = ECON_METRICS[state.econMetric] || ECON_METRICS.year1Revenue;
    $$('button', dom.econMetric).forEach((b) => {
      const on = b.getAttribute('data-metric') === state.econMetric;
      b.classList.toggle('is-active', on);
      b.setAttribute('aria-selected', on ? 'true' : 'false');
    });
    const allRows = state.top7.map((i) => i.scenarios.rows);
    const max = metric.max || Math.max.apply(null, allRows.flat().map(metric.val)) * 1.03;
    dom.economicsChart.innerHTML = state.top7.map((i, idx) => {
      const bars = i.scenarios.rows.map((r, k) => {
        const v = metric.val(r);
        const w = Math.max(2.5, Math.min(100, (v / max) * 100));
        const cls = ['cons', 'base', 'aggr'][k];
        return '<div class="econ-bar-line"><span class="econ-bar-name">' + esc(r.label) + '</span>' +
          '<span class="econ-bar-track"><i class="econ-fill ' + cls + '" style="width:' + w.toFixed(1) + '%"></i></span>' +
          '<span class="econ-bar-value">' + metric.fmt(v) + '</span></div>';
      }).join('');
      return '<div class="econ-row" role="button" tabindex="0" data-open-idea="' + esc(i.id) + '" aria-label="بازکردن پرونده ' + esc(i.title) + '">' +
        '<div class="econ-label"><span class="econ-rank">' + faInt(i.rank).padStart(2, '۰') + '</span>' +
        '<div><strong>' + esc(i.title) + '</strong><small>' + esc(i.sector) + ' · ' + esc(i.businessModel) + '</small></div></div>' +
        '<div class="econ-bars">' + bars + '</div></div>';
    }).join('');
    const details = state.top7.map((i) => {
      const base = i.scenarios.rows.find((r) => r.key === 'base') || i.scenarios.rows[1];
      return '<details class="econ-assump"><summary>فرض‌های «' + esc(i.title) + '»</summary>' +
        '<p>' + esc(i.scenarios.assumptions) + '</p><p><b>سناریوی پایه:</b> ' + esc(base.note) + '</p></details>';
    }).join('');
    dom.econFoot.innerHTML = '<p style="margin:0">واحد نمودار: <b>' + esc(metric.unit) + '</b> · ارقام روی میله‌ها ' + esc(metric.label) + '‌اند. هر ردیف را بزنید تا پرونده‌ی کامل باز شود. ارقام «برآورد» هستند، نه پیش‌بینی.</p>' +
      '<div class="econ-assumptions">' + details + '</div>';
  }

  /* ======================================================================
     MATRIX
     ====================================================================== */
  function chip(label, count, active, attr) {
    return '<button type="button" class="filter-chip" aria-pressed="' + (active ? 'true' : 'false') + '" ' + attr + '>' +
      esc(label) + '<span class="count">' + faInt(count) + '</span></button>';
  }
  function renderMatrixControls() {
    const sectors = Array.from(new Set(state.ideas.map((i) => i.sector)));
    dom.sectorFilters.innerHTML = chip('همه بخش‌ها', state.ideas.length, state.filters.sector === 'all', 'data-filter-sector="all"') +
      sectors.map((s) => chip(s, state.ideas.filter((i) => i.sector === s).length, state.filters.sector === s, 'data-filter-sector="' + esc(s) + '"')).join('');
    const tiers = ['all', 'top7', 'shortlist', 'parked'];
    const tierNames = { all: 'همه وضعیت‌ها', top7: 'هفت‌گانه', shortlist: 'نیمه‌نهایی', parked: 'کنارگذاشته' };
    dom.tierFilters.innerHTML = tiers.map((t) => chip(tierNames[t], t === 'all' ? state.ideas.length : state.ideas.filter((i) => i.tier === t).length, state.filters.tier === t, 'data-filter-tier="' + t + '"')).join('');
    dom.matrixSort.value = state.filters.sort;
  }
  function renderMatrixHead() {
    dom.matrixHead.innerHTML = '<tr><th scope="col" title="رتبه بر اساس امتیاز وزنی">رتبه</th>' +
      '<th scope="col">ایده</th><th scope="col" title="امتیاز وزنی از ۱۰۰">امتیاز</th>' +
      state.meta.criteria.map((c) => '<th scope="col" title="' + esc(c.hint) + '"><span>' + esc(c.short) + '</span></th>').join('') +
      '<th scope="col">وضعیت</th></tr>';
  }
  function scoreCellStyle(v) {
    if (v >= 8) return 'background:rgba(212,255,79,' + (0.11 + (v - 7) * 0.055).toFixed(3) + ');color:#e7ffa6';
    if (v >= 6) return 'background:rgba(212,255,79,0.055);color:#d8d4c8';
    if (v >= 4) return 'background:rgba(244,240,230,0.035);color:#aaa69d';
    return 'background:rgba(255,107,74,' + (0.09 + (4 - v) * 0.05).toFixed(3) + ');color:#ffb3a1';
  }
  function searchBlob(i) {
    return norm([i.id, i.title, i.tagline, i.category, i.sector, i.audience, i.wedge, i.reason, i.businessModel,
      i.decision, TIER_LABEL[i.tier], i.repos.map((r) => r.name).join(' ')].join(' '));
  }
  function currentMatrixList() {
    const q = norm(state.filters.search);
    let list = state.ideas.filter((i) => {
      if (state.filters.sector !== 'all' && i.sector !== state.filters.sector) return false;
      if (state.filters.tier !== 'all' && i.tier !== state.filters.tier) return false;
      if (q && !i._blob.includes(q)) return false;
      return true;
    });
    const sort = state.filters.sort;
    list = list.slice().sort((a, b) => {
      if (sort === 'title') return a.title.localeCompare(b.title, 'fa');
      if (sort && sort !== 'rank') return (b.scores[sort] - a.scores[sort]) || (a.rank - b.rank);
      return a.rank - b.rank;
    });
    return list;
  }
  function renderMatrix() {
    const list = currentMatrixList();
    const criteria = state.meta.criteria;
    const active = !!(norm(state.filters.search) || state.filters.sector !== 'all' || state.filters.tier !== 'all');
    dom.matrixCount.textContent = faInt(list.length) + ' ایده' + (active ? ' از ' + faInt(state.ideas.length) : '');
    const table = dom.matrixHead.closest('table');
    if (table) table.hidden = list.length === 0;
    dom.matrixEmpty.hidden = list.length !== 0;
    dom.matrixBody.innerHTML = list.map((i) => (
      '<tr class="tier-' + esc(i.tier) + '" data-open-idea="' + esc(i.id) + '" tabindex="0" role="button" aria-label="بازکردن پرونده ' + esc(i.title) + '">' +
        '<td><span class="rank-num">' + faInt(i.rank) + '</span></td>' +
        '<td><span class="m-title">' + esc(i.title) + '</span><span class="m-sub">' + esc(i.category) + '</span></td>' +
        '<td><span class="score-pill">' + faDec(i.score) + '</span></td>' +
        criteria.map((c) => {
          const v = i.scores[c.key];
          return '<td title="' + esc(c.label) + ': ' + faInt(v) + ' از ۱۰"><span class="cell-score" style="' + scoreCellStyle(v) + '">' + faInt(v) + '</span></td>';
        }).join('') +
        '<td><span class="tier-badge tier-' + esc(i.tier) + '">' + esc(TIER_LABEL[i.tier]) + '</span>' +
          (i.gate && i.gate.passed ? '' :
            '<span class="gate-pill is-fail" title="گیت ساخت سریع: ' + esc((i.gate ? i.gate.checks.filter((c) => !c.ok).map((c) => c.detail) : []).join(' · ')) + '">گیت ×</span>') +
        '</td>' +
      '</tr>'
    )).join('');
  }

  /* ======================================================================
     CONSTRAINTS, METHOD, SOURCES
     ====================================================================== */
  function sourceChip(id, compact) {
    const s = state.sources.get(id);
    const title = s ? s.title : id;
    return '<button type="button" class="source-chip' + (compact ? ' source-chip-sm' : '') + '" data-goto-source="' + esc(id) + '" title="' + esc(id + ' — ' + title) + '">' +
      '<span class="chip-id">' + esc(id) + '</span>' + (compact ? '' : '<span class="chip-text">' + esc(title) + '</span>') + '</button>';
  }
  function sourceChips(ids, compact) {
    return (ids || []).map((id) => sourceChip(id, compact)).join('');
  }

  function renderConstraints() {
    dom.constraintsGrid.innerHTML = (state.data.constraints || []).map((c) => {
      const sev = SEV_CLASS[c.level] || 'medium';
      return '<article class="constraint-card sev-' + sev + '">' +
        '<div class="constraint-top"><span class="constraint-id">' + esc(c.id) + '</span><span class="sev-pill">' + esc(c.level) + '</span></div>' +
        '<h3>' + esc(c.title) + '</h3>' +
        '<p class="constraint-summary">' + esc(c.summary) + '</p>' +
        '<p class="constraint-implication"><b>پیامد طراحی</b>' + esc(c.implication) + '</p>' +
        '<div class="constraint-foot"><span>شاهد:</span>' + sourceChips(c.sources, true) + '</div>' +
      '</article>';
    }).join('');
  }

  function renderGateBar() {
    const g = state.meta.method && state.meta.method.gates;
    if (!g || !dom.gateBar) return;
    const total = state.ideas.length;
    const passed = state.ideas.filter((i) => i.gate && i.gate.passed).length;
    dom.gateBar.innerHTML =
      '<div class="gate-intro"><span class="gate-stamp">گیت ساخت سریع</span><p>' + esc(g.summary) + '</p></div>' +
      '<ul class="gate-items">' + (g.items || []).map((it, idx) => (
        '<li><span class="gate-step">' + esc(it.id || ('G' + (idx + 1))) + '</span><div><b>' + esc(it.label) + '</b><span>' + esc(it.detail) + '</span></div></li>'
      )).join('') + '</ul>' +
      '<div class="gate-count"><strong>' + faInt(passed) + ' از ' + faInt(total) + '</strong><span>ایده از شرط‌های گیت رد شدند؛ هفت برنده‌ی نهایی هر پنج شرط (از جمله MVP حداکثر ۸ هفته) را دارند و رادار روزانه هم فقط نامزدهای ردشده از همین گیت را پیشنهاد می‌دهد.</span></div>';
  }

  /* ======================================================================
     DAILY GITHUB RADAR
     ====================================================================== */
  function repoLink(r) {
    return '<a class="radar-repo-link" href="' + esc(safeUrl(r.url)) + '" target="_blank" rel="noopener noreferrer" dir="ltr">' +
      esc(r.full_name || r.name) + '<span aria-hidden="true">↗</span></a>';
  }
  function gateChecksHtml(gate) {
    return '<ul class="mini-checks" aria-label="شرط‌های گیت">' + (gate && gate.checks || []).map((c) => (
      '<li class="' + (c.ok ? 'is-ok' : 'is-fail') + '" title="' + esc(c.detail) + '"><span aria-hidden="true">' + (c.ok ? '✓' : '×') + '</span>' + esc(c.label) + '</li>'
    )).join('') + '</ul>';
  }
  function radarStat(value, label, sub, accent) {
    return '<div class="radar-stat' + (accent ? ' radar-stat-' + accent : '') + '"><strong>' + esc(value) + '</strong><span>' + esc(label) + '</span>' + (sub ? '<small>' + esc(sub) + '</small>' : '') + '</div>';
  }
  function renderRadarSection() {
    const r = state.radar;
    if (!dom.radarWrap) return;
    if (!r) {
      dom.radarWrap.innerHTML = '<div class="panel"><p class="empty-state" style="margin:0">داده‌ی رادار هنوز ساخته نشده است. ابتدا خزنده را اجرا کنید، سپس <code dir="ltr">cargo run -p capital-pipeline -- radar</code> و <code dir="ltr">cargo run -p capital-pipeline -- build</code>.</p></div>';
      return;
    }
    const st = r.stats || {};
    const firstRun = (r.state && r.state.days_tracked <= 1);
    dom.radarStats.innerHTML = [
      radarStat(faInt(st.radar_repos), 'مخزن اسکن‌شده', 'در ' + faInt((r.queries || []).length) + ' کوئری امروز', 'lime'),
      radarStat(faInt(st.new_to_portfolio), 'تازه برای سبد', 'بیرون از مخازن ۲۶ ایده', ''),
      radarStat(faInt(st.new_today), 'تازه امروز', firstRun ? 'نقطه‌ی شروع؛ تاریخچه از فردا' : 'نسبت به اجرای قبلی', ''),
      radarStat(faInt(st.proposals), 'پیشنهاد ردشده از گیت', faInt(st.add) + ' افزودن · ' + faInt(st.replace) + ' جایگزینی', 'lime'),
      radarStat(faInt(st.seeds), 'بذر ایده‌ی تازه', 'بدون تطابق با ۲۶ ایده', ''),
      radarStat(faInt(st.applied), 'اعمال‌شده با تأیید انسان', 'فقط از radar_decisions.json', st.applied ? 'coral' : ''),
    ].join('');

    const known = (r.known_in_radar || []).length;
    dom.radarMeta.textContent = 'اجرای ' + faDate(r.generated_at) + ' · ' + faInt(known) + ' از مخازن فعلی سبد دوباره دیده شد';
    dom.radarQueries.innerHTML = (r.queries || []).map((q) => (
      '<li class="' + (q.ok ? 'is-ok' : 'is-fail') + '">' +
        '<span class="audit-mark" aria-hidden="true">' + (q.ok ? '✓' : '×') + '</span>' +
        '<div><b>' + esc(q.label) + '</b><code dir="ltr" title="' + esc(q.query) + '">' + esc(q.query || '') + '</code>' +
        '<small>' + esc(q.scope || '') + '</small></div>' +
        '<span class="radar-q-count">' + (q.ok ? faInt(q.total_count || 0) + ' نتیجه' : esc(q.status || 'ناموفق')) +
        (q.ok ? '<small>' + faInt(q.returned || 0) + ' بازخوانی‌شده</small>' : '') + '</span>' +
      '</li>'
    )).join('');

    const applied = r.applied || [];
    const errors = r.decision_errors || [];
    if (applied.length || errors.length) {
      dom.radarApplied.hidden = false;
      dom.radarApplied.innerHTML = applied.map((a) => (
        '<p class="applied-line"><b>اعمال شد:</b> «' + esc(a.repo.name) + '» ' + (a.kind === 'replace' ? 'جایگزین «' + esc(a.replace_repo || '') + '» شد' : 'به ترکیب اضافه شد') +
        ' در ایده‌ی «' + esc(a.target_idea) + '» — تأیید ' + esc(faDate(a.approved_at)) + '</p>'
      )).join('') + errors.map((e) => '<p class="applied-line is-error" dir="auto">' + esc(e) + '</p>').join('');
    } else {
      dom.radarApplied.hidden = true;
    }

    const proposals = r.proposals || [];
    dom.radarProposals.innerHTML = proposals.length ? proposals.map((p) => {
      const m = p.match;
      const kindLabel = p.kind === 'replace' ? 'جایگزینی' : 'افزودن به ترکیب';
      const rep = p.replace_repo;
      return '<article class="radar-card">' +
        '<header class="radar-card-top">' +
          '<span class="kind-pill kind-' + esc(p.kind) + '">' + esc(kindLabel) + '</span>' +
          '<span class="match-pill" title="امتیاز تطابق کلیدواژه‌ای از ۱۰۰ — هم‌مقیاس با امتیاز وزنی ۲۶ ایده نیست">تطابق ' + faInt(m.score) + '</span>' +
        '</header>' +
        '<h4>' + repoLink(p) + '</h4>' +
        '<p class="radar-desc" dir="auto">' + esc(p.description || 'بدون توضیح انگلیسی در GitHub') + '</p>' +
        '<div class="radar-meta-row"><span>★ ' + faInt(p.stars) + '</span><span>' + esc(p.license || 'بدون مجوز روشن') + '</span>' +
          '<span>ساخت ' + (p.created_days != null ? faInt(p.created_days) + ' روز پیش' : '—') + '</span>' +
          '<span>آخرین تغییر ' + (p.pushed_days != null ? faInt(p.pushed_days) + ' روز پیش' : '—') + '</span></div>' +
        '<div class="radar-match"><span>→ ایده‌ی هدف: <button type="button" class="link-btn" data-open-idea="' + esc(m.idea_id) + '">' + esc(m.idea_title) + '</button></span>' +
          '<span class="radar-shared" dir="ltr">' + esc((m.shared || []).join(' · ')) + '</span></div>' +
        (rep ? '<p class="radar-replace">جایگزین پیشنهادی برای «' + esc(rep.name) + '» (' + faInt(rep.stars) + ' ستاره) — نقش فعلی: ' + esc(rep.role || '—') + '</p>' : '') +
        '<p class="radar-reason">' + esc(p.reason) + '</p>' +
        gateChecksHtml(p.gate) +
        '<footer class="radar-card-foot"><button type="button" class="btn btn-ghost btn-sm" data-open-idea="' + esc(m.idea_id) + '">بازکردن پرونده‌ی «' + esc(m.idea_title) + '»</button>' +
          '<span class="pending-pill">در انتظار تأیید انسانی</span></footer>' +
      '</article>';
    }).join('') : '<p class="empty-state">امروز هیچ نامزدی همه‌ی شرط‌های گیت را با هم نداشت؛ پیشنهادی برای تأیید نیست.</p>';

    const recent = r.recent || [];
    dom.radarRecentMeta.textContent = faInt(st.gate_failed || 0) + ' ردشده از گیت · ' + faInt(st.unmatched || 0) + ' بدون تطابق';
    dom.radarRecent.innerHTML = recent.map((c) => (
      '<li>' +
        '<div class="recent-head">' + repoLink(c) +
          '<span class="recent-stars">★ ' + faInt(c.stars) + ' · ' + esc(c.license || 'مجوز نامشخص') + '</span></div>' +
        '<p class="recent-desc" dir="auto">' + esc((c.description || 'بدون توضیح').slice(0, 130)) + '</p>' +
        '<div class="recent-fail">' + (c.failed_labels || []).map((f) => '<span>' + esc(f) + '</span>').join('') +
          (c.match ? '<em>نزدیک‌ترین ایده: ' + esc(c.match.idea_title) + ' (' + faInt(c.match.score) + ')</em>' : '') + '</div>' +
      '</li>'
    )).join('') || '<li class="empty-state">موردی ثبت نشده است.</li>';

    const seeds = r.seeds || [];
    dom.radarSeeds.innerHTML = seeds.length ? seeds.map((s) => (
      '<div class="seed-card">' +
        '<p class="seed-label">' + esc(s.label) + '</p>' +
        '<div class="seed-repos">' + s.repos.map((x) => '<span>' + repoLink(x) + '<small>★ ' + faInt(x.stars) + ' · ' + esc(x.license || '—') + '</small></span>').join('<i aria-hidden="true">+</i>') + '</div>' +
        '<p class="seed-reason">' + esc(s.reason) + '</p>' +
      '</div>'
    )).join('') : '<p class="empty-state" style="margin:0">امروز جفت هم‌تمی میان مخازن بی‌تطابق پیدا نشد.</p>';

    const ai = r.ideation || {};
    const candidates = ai.candidates || [];
    dom.radarAiMeta.textContent = ai.status === 'reviewed' ? faDate(ai.generated_at) + (ai.promoted ? ' · ارتقا انجام شد' : ' · یک درخواست مدل') : 'نیازمند تنظیم مدل';
    dom.radarAiIdeas.innerHTML = candidates.length ? candidates.map((c) => {
      const debate = c.debate || {};
      const evidence = c.demand_evidence || [];
      return '<section class="ai-idea-card"><div class="ai-idea-head"><h4>' + esc(c.title || 'ایده‌ی بی‌عنوان') + '</h4><strong>' + (c.score_out_of_10 == null ? '—' : esc(c.score_out_of_10)) + ' / ۱۰</strong></div>' +
        '<p><b>مشتری:</b> ' + esc(c.customer || 'نامشخص') + ' · <b>پیشنهاد:</b> ' + esc(c.offer || 'نامشخص') + '</p>' +
        '<p><b>MVP:</b> ' + esc(c.mvp || 'نامشخص') + ' · <b>قیمت:</b> ' + esc(c.price_toman || 'نیازمند بررسی') + '</p>' +
        (evidence.length ? '<ul class="ai-evidence">' + evidence.slice(0, 3).map((e) => '<li>' + esc(e.claim || 'شاهد بازار') + ' · <a href="' + esc(safeUrl(e.url)) + '" target="_blank" rel="noopener noreferrer">منبع ↗</a></li>').join('') + '</ul>' : '') +
        '<ul>' + [['founder','بنیان‌گذار'],['buyer','خریدار شکاک'],['engineer','مهندس'],['growth','رشد'],['investor','سرمایه‌گذار']].map(([role,label]) => debate[role] ? '<li><b>' + label + ':</b> ' + esc(debate[role]) + '</li>' : '').join('') + '</ul>' +
        '<p class="ai-idea-verdict">' + esc(ai.promoted ? ('به امتیاز ' + ai.candidates[0].weighted_score_100 + ' رسید و ایده‌ی ' + (ai.replaced_id || '') + ' را جایگزین کرد.') : (ai.promotion_reason || c.decision || '')) + '</p></section>';
    }).join('') : '<p class="empty-state" style="margin:0">' + (ai.status === 'needs_configuration' ? 'داوری مولد هنوز فعال نیست. برای اجرای روزانه، IDEA_API_KEY را در GitHub Secrets و IDEA_API_URL و IDEA_MODEL را در Variables ثبت کن.' : 'در این اجرا نامزد تازه‌ای برای داوری ساخته نشد.') + '</p>';

    const hist = (r.state && r.state.history) || [];
    const maxVal = Math.max.apply(null, hist.map((h) => h.new_today || 0).concat([1]));
    dom.radarHistoryMeta.textContent = hist.length + ' روز ثبت‌شده · ' + faInt(st.tracked || 0) + ' مخزن در حافظه';
    dom.radarHistory.innerHTML = '<div class="hist-bars" role="img" aria-label="نمودار تعداد مخازن تازه‌ی کشف‌شده در روزهای اخیر">' + hist.map((h) => (
      '<div class="hist-col" title="' + esc(h.date + ' — ' + h.radar_repos + ' مخزن، ' + h.new_today + ' تازه، ' + h.proposals + ' پیشنهاد') + '">' +
        '<span class="hist-val">' + faInt(h.new_today || 0) + '</span>' +
        '<i style="height:' + Math.max(6, Math.round(((h.new_today || 0) / maxVal) * 62)) + 'px"></i>' +
        '<small>' + esc(faDate(h.date)) + '</small>' +
      '</div>'
    )).join('') + '</div>' + (firstRun ? '<p class="radar-method">امروز اولین اجرای ثبت‌شده است؛ از اجرای بعدی، «تازه امروز» فقط مخازنی است که در اجرای قبلی دیده نشده بودند.</p>' : '');
    dom.radarMethod.textContent = r.method || '';
  }

  function renderMethod() {
    const m = state.meta;
    dom.methodSteps.innerHTML = (m.method.steps || []).map((t, idx) => (
      '<li><span class="step-num">' + faInt(idx + 1) + '</span><p style="margin:0">' + esc(t) + '</p></li>'
    )).join('');
    dom.limitsList.innerHTML = (m.method.limitations || []).map((t) => '<li>' + esc(t) + '</li>').join('');
    const maxW = Math.max.apply(null, m.criteria.map((c) => m.weights[c.key]));
    dom.weightsList.innerHTML = m.criteria.map((c) => {
      const w = m.weights[c.key];
      return '<div class="weight-row" title="' + esc(c.label + ': ' + faInt(w) + ' از ۱۰۰') + '">' +
        '<span class="weight-label">' + esc(c.label) + '</span>' +
        '<span class="weight-track"><i class="weight-fill" style="width:' + ((w / maxW) * 100).toFixed(1) + '%"></i></span>' +
        '<span class="weight-val">' + faInt(w) + '</span></div>';
    }).join('');
    dom.methodNote.textContent = m.method.scoring;

    const crawl = m.crawl;
    if (!crawl) { dom.crawlMeta.textContent = 'گزارشی موجود نیست'; dom.crawlList.innerHTML = '<li class="audit-desc">گزارش خزش در دسترس نیست.</li>'; return; }
    const okCount = crawl.sources.filter((s) => s.ok).length;
    dom.crawlMeta.textContent = faInt(okCount) + ' از ' + faInt(crawl.sources.length) + ' منبع موفق';
    dom.crawlList.innerHTML = crawl.sources.map((s) => {
      const bits = [];
      if (s.ok) {
        if (s.items != null) bits.push(faInt(s.items) + ' آیتم');
        if (s.bytes) bits.push(faInt(Math.round(s.bytes / 1024)) + ' KB');
      } else if (s.status === 'robots_disallowed') {
        bits.push('robots.txt اجازه نداد');
      } else if (s.http_status) {
        bits.push('کد ' + faInt(s.http_status) + ' — مسدود');
      } else {
        bits.push('ناموفق');
      }
      const hash = s.sha256 ? s.sha256.slice(0, 10) : '—';
      const tip = 'SHA-256: ' + (s.sha256 || '—') + (s.raw_file ? ' · فایل: ' + s.raw_file : '');
      return '<li class="audit-item' + (s.ok ? '' : ' is-fail') + '" title="' + esc(tip) + '">' +
        '<span class="audit-mark" aria-hidden="true">' + (s.ok ? '✓' : '×') + '</span>' +
        '<span><a class="audit-name" href="' + esc(safeUrl(s.url)) + '" target="_blank" rel="noopener noreferrer">' + esc(s.name) + '</a>' +
        '<span class="audit-desc">' + esc(bits.join(' · ')) + '</span></span>' +
        '<span class="audit-hash" aria-hidden="true">' + esc(hash) + '</span></li>';
    }).join('');
  }

  function renderSources() {
    const q = norm(dom.sourceSearch.value || '');
    const all = state.data.sources || [];
    const list = all.filter((s) => {
      if (!q) return true;
      return norm([s.id, s.title, s.publisher, s.claim, s.kind, s.confidence].join(' ')).includes(q);
    });
    dom.sourcesCount.textContent = q ? faInt(list.length) + ' از ' + faInt(all.length) : faInt(all.length) + ' منبع';
    if (!list.length) {
      dom.sourcesList.innerHTML = '<p class="empty-state" style="grid-column:1/-1">منبعی با این عبارت پیدا نشد.</p>';
      return;
    }
    dom.sourcesList.innerHTML = list.map((s) => {
      const kc = KIND_CLASS[s.kind] || 'other';
      return '<article class="source-card" id="src-' + esc(s.id) + '">' +
        '<div class="source-head"><span class="source-id">' + esc(s.id) + '</span>' +
        '<span class="source-kind kind-' + kc + '">' + esc(s.kind) + '</span>' +
        '<span class="source-conf">اعتماد: ' + esc(s.confidence) + '</span></div>' +
        '<h4><a href="' + esc(safeUrl(s.url)) + '" target="_blank" rel="noopener noreferrer">' + esc(s.title) +
        '<span class="source-arrow" aria-hidden="true">↗</span></a></h4>' +
        '<p class="source-pub">' + esc(s.publisher) + ' · دریافت ' + esc(faDate(s.retrieved)) + '</p>' +
        '<p class="source-claim" dir="auto">' + esc(s.claim) + '</p>' +
      '</article>';
    }).join('');
  }

  /* ======================================================================
     IDEA SHEET
     ====================================================================== */
  function sheetHeader(idea) {
    const badge = idea.tier === 'top7'
      ? '<span class="badge badge-lime">هفت‌گانه ۲۰۲۷</span>'
      : '<span class="badge ' + TIER_BADGE[idea.tier] + '">' + esc(TIER_LABEL[idea.tier]) + '</span>';
    return '<div class="sheet-bar"><div class="sheet-bar-meta">' +
      '<span class="sheet-rank">رتبه ' + faInt(idea.rank) + ' از ' + faInt(state.ideas.length) + '</span>' + badge +
      '<span class="sheet-rank" dir="ltr">' + esc(idea.id) + '</span></div>' +
      '<button type="button" class="sheet-close" data-close-sheet aria-label="بستن پرونده" title="بستن (Esc)">×</button></div>';
  }
  function scoreBox(idea) {
    return '<div class="sheet-scorebox"><div class="bigscore">' + faDec(idea.score) + '</div>' +
      '<span>امتیاز وزنی از ۱۰۰</span><div class="scorebar"><i style="width:' + idea.score + '%"></i></div>' +
      '<small>' + esc(idea.decision) + '</small></div>';
  }
  function sheetFacts(idea, withMvp) {
    const stars = idea.repos.reduce((a, r) => a + r.stars, 0);
    const facts = [
      ['مدل درآمد', idea.businessModel],
      ['مخاطب', idea.audience],
      withMvp ? ['زمان MVP', faInt(idea.mvp.weeks) + ' هفته · تیم یک‌نفره'] : ['بخش', idea.sector],
      ['ترکیب مخازن', faInt(idea.repos.length) + ' مخزن · ' + faStars(stars) + ' ستاره'],
    ];
    return '<dl class="sheet-facts">' + facts.map((f) => (
      '<div><dt>' + esc(f[0]) + '</dt><dd>' + esc(f[1]) + '</dd></div>'
    )).join('') + '</dl>';
  }
  function scoreDetails(idea, open) {
    const items = state.meta.criteria.map((c) => {
      const v = idea.scores[c.key];
      return '<div class="score-line" title="' + esc(c.label + ' — وزن ' + faInt(state.meta.weights[c.key]) + ' از ۱۰۰') + '">' +
        '<span class="sl-label">' + esc(c.short) + '</span>' +
        '<span class="sl-track"><i class="sl-fill" style="width:' + (v * 10) + '%"></i></span>' +
        '<span class="sl-val">' + faInt(v) + '</span></div>';
    }).join('');
    return '<details class="score-details"' + (open ? ' open' : '') + '><summary>پروفایل کامل ده معیار (از ۱۰)</summary>' +
      '<div class="score-profile">' + items + '</div></details>';
  }
  function gateNote(idea) {
    const g = idea.gate;
    if (!g) return '';
    if (g.passed) {
      const extra = g.full ? '' : ' طول MVP فقط برای هفت‌گانه بررسی می‌شود؛ بقیه‌ی شرط‌ها برقرار است.';
      return '<p class="sheet-gate is-pass"><b>گیت ساخت سریع ✓</b> ' + esc(g.checks.map((c) => c.label).join('، ')) + ' برقرار است.' + extra + '</p>';
    }
    const fails = g.checks.filter((c) => !c.ok).map((c) => c.detail).join(' · ');
    return '<p class="sheet-gate is-fail"><b>گیت ساخت سریع ×</b> ' + esc(fails) + ' — همین شرط‌ها این ایده را از هفت‌گانه بیرون گذاشته‌اند.</p>';
  }
  function sheetHero(idea, withHook) {
    return '<section class="sheet-hero">' +
      '<p class="kicker">' + esc(idea.category) + '</p>' +
      '<h2 id="sheetTitle">' + esc(idea.title) + '</h2>' +
      '<p class="sheet-tagline">' + esc(idea.tagline) + '</p>' +
      (withHook && idea.hook ? '<p class="sheet-hook">' + esc(idea.hook) + '</p>' : '') +
      '<div class="sheet-hero-grid">' + scoreBox(idea) + sheetFacts(idea, withHook) + '</div>' +
      gateNote(idea) +
    '</section>';
  }
  function sec(title, body) {
    return '<section class="sheet-section"><h3>' + title + '</h3>' + body + '</section>';
  }
  function bullets(arr, cls) {
    return '<ul class="bullet-list ' + (cls || '') + '">' + (arr || []).map((t) => '<li>' + esc(t) + '</li>').join('') + '</ul>';
  }
  function renderRepos(idea) {
    const notes = new Map((idea.repoNotes || []).map((n) => [n.name, n.note]));
    return '<div class="repo-list">' + idea.repos.map((r) => (
      '<div class="repo-card">' +
        '<div class="repo-main"><a class="repo-name" href="' + esc(safeUrl(r.url)) + '" target="_blank" rel="noopener noreferrer">' + esc(r.name) + '<span class="ext" aria-hidden="true">↗</span></a>' +
        '<p class="repo-role">' + esc(r.role) + '</p></div>' +
        '<div class="repo-stats"><span class="repo-stars">' + faInt(r.stars) + ' ستاره</span><span class="repo-license">' + esc(r.license) + '</span></div>' +
        (notes.get(r.name) ? '<p class="repo-note">' + esc(notes.get(r.name)) + '</p>' : '') +
      '</div>'
    )).join('') + '</div>';
  }
  function renderCompetitors(idea) {
    return '<div class="comp-grid">' + (idea.competitors || []).map((c) => {
      const link = /^https?:\/\//i.test(c.url || '')
        ? '<a class="comp-link" href="' + esc(c.url) + '" target="_blank" rel="noopener noreferrer">مشاهده ↗</a>' : '';
      return '<div class="comp-card"><div class="comp-head"><strong>' + esc(c.name) + '</strong>' + link + '</div>' +
        '<p>' + esc(c.note) + '</p>' + (c.source ? sourceChip(c.source, true) : '') + '</div>';
    }).join('') + '</div>';
  }
  function renderPricing(idea) {
    const rows = (idea.pricing || []).map((p) => {
      const price = (p.price === 0 || p.price === '0') ? 'رایگان' : (typeof p.price === 'number' ? faInt(p.price) : esc(p.price));
      return '<tr><td>' + esc(p.plan) + '</td><td class="price">' + price + '</td><td class="unit">' + esc(p.unit) + '</td>' +
        '<td>' + esc(p.for) + '</td><td>' + esc(p.note) + '</td></tr>';
    }).join('');
    return '<div class="table-scroll"><table class="price-table"><thead><tr><th>پلن</th><th>قیمت</th><th>واحد</th><th>برای چه کسی</th><th>یادداشت</th></tr></thead><tbody>' + rows + '</tbody></table></div>';
  }
  function renderScenarios(idea) {
    const rows = idea.scenarios.rows;
    const maxRev = Math.max.apply(null, rows.map((r) => r.year1Revenue));
    return '<p class="assumptions"><b>فرض‌ها:</b> ' + esc(idea.scenarios.assumptions) + '</p>' +
      '<div class="scenario-grid">' + rows.map((r) => (
        '<div class="scenario-card scenario-' + esc(r.key) + '">' +
          '<div class="sc-label"><strong>' + esc(r.label) + '</strong><span>' + esc(r.customers) + '</span></div>' +
          '<div class="sc-revenue">' + faInt(r.year1Revenue) + ' <small>میلیون تومان درآمد سال اول</small></div>' +
          '<span class="sc-bar" aria-hidden="true"><i style="width:' + ((r.year1Revenue / maxRev) * 100).toFixed(1) + '%"></i></span>' +
          '<div class="sc-stats">' +
            '<div><span>MRR پایان سال</span><b>' + faInt(r.exitMrr) + ' م.ت/ماه</b></div>' +
            '<div><span>هزینه سال اول</span><b>' + faInt(r.year1Cost) + ' م.ت</b></div>' +
            '<div><span>حاشیه سود</span><b>' + faPct(r.margin) + '</b></div>' +
          '</div>' +
          '<p class="sc-note">' + esc(r.note) + '</p>' +
        '</div>'
      )).join('') + '</div>';
  }
  function renderTop7Sheet(idea) {
    const a = idea.architecture;
    const flow = '<ol class="flow-list">' + (a.dataFlow || []).map((t) => '<li>' + esc(t) + '</li>').join('') + '</ol>' +
      '<div class="arch-notes"><p class="arch-note"><b>میزبانی</b>' + esc(a.hosting) + '</p>' +
      '<p class="arch-note"><b>مجوزها و انطباق</b>' + esc(a.licenseNotes) + '</p></div>';
    const competitorsBody = '<p>' + esc(idea.gapDetail) + '</p>' + renderCompetitors(idea);
    const mvpBody = bullets(idea.mvp.scope, 'lime') + '<h4>عمداً در MVP نیست</h4>' + bullets(idea.mvp.notNow, 'muted');
    const kpiBody = '<div class="kpi-list">' + (idea.kpis || []).map((k) => (
      '<div class="kpi-item"><span>' + esc(k.label) + '</span><strong>' + esc(k.target) + '</strong></div>'
    )).join('') + '</div><p class="confidence"><b>اعتماد شواهد:</b> ' + esc(idea.confidence) + '</p>';
    const growthBody = '<div class="growth-grid">' +
      '<div class="growth-box"><h4>کانال‌های جذب</h4>' + bullets(idea.acquisition, 'lime') + '</div>' +
      '<div class="growth-box"><h4>حلقه ویروسی</h4><p>' + esc(idea.viralLoop) + '</p></div></div>';
    const risksBody = '<div class="risk-list">' + (idea.risks || []).map((r) => (
      '<div class="risk-row"><span class="risk-pill risk-' + (SEV_CLASS[r.severity] || 'medium') + '">' + esc(r.severity) + '</span>' +
      '<div class="risk-body"><strong>' + esc(r.risk) + '</strong><span><b>مهار:</b> ' + esc(r.mitigation) + '</span></div></div>'
    )).join('') + '</div>';
    const planBody = '<ol class="plan-list">' + (idea.plan30 || []).map((p) => (
      '<li class="plan-week"><div class="week-tag"><span class="week-num">هفته</span><span class="week-big">' + faInt(p.week) + '</span></div>' +
      '<div class="week-body"><h4>' + esc(p.title) + '</h4><ul class="week-items">' + p.items.map((t) => '<li>' + esc(t) + '</li>').join('') + '</ul>' +
      '<span class="week-kpi">خروجی هفته: ' + esc(p.kpi) + '</span></div></li>'
    )).join('') + '</ol>';
    const sourcesBody = '<div class="sheet-sources">' + sourceChips(idea.sources, false) + '</div>';

    return '<div class="sheet-content">' + sheetHero(idea, true) +
      sec('پروفایل امتیاز', scoreDetails(idea, false)) +
      sec('مسئله', bullets(idea.problem) + '<h4>شکاف رقابتی و شاهد بازار</h4><p>' + esc(idea.gapDetail) + '</p>' + renderCompetitors(idea)) +
      sec('ترکیب مخازن', renderRepos(idea)) +
      sec('معماری پیشنهادی', '<p>' + esc(a.summary) + '</p>' + flow) +
      sec('قیمت‌گذاری و مدل درآمد', renderPricing(idea) + '<p style="margin-top:11px">' + esc(idea.revenueModelDetail) + '</p>') +
      sec('سناریوهای مالی سال اول', renderScenarios(idea)) +
      '<div class="sheet-two-col">' +
        '<div class="sheet-section"><h3>MVP ' + faInt(idea.mvp.weeks) + ' هفته‌ای</h3>' + mvpBody + '</div>' +
        '<div class="sheet-section"><h3>شاخص‌های ۳۰ روز اول</h3>' + kpiBody + '</div>' +
      '</div>' +
      sec('موتور رشد', growthBody) +
      sec('ریسک‌ها و مهار', risksBody) +
      sec('نقشه ۳۰ روزه', planBody) +
      sec('منابع این پرونده', sourcesBody) +
      '<p class="sheet-footnote">همه‌ی ارقام مالی این پرونده «برآورد سناریویی» به میلیون تومان‌اند و نه پیش‌بینی قطعی. پیش از فروش تجاری، مجوز و کیفیت فارسی هر مخزن را دوباره ارزیابی کنید. «رقیب پیدا نشد» به معنای «رقیب وجود ندارد» نیست.</p>' +
    '</div>';
  }
  function renderShortSheet(idea) {
    const verdicts = '<div class="verdict-grid">' + ['founder', 'skeptic', 'engineer', 'growth', 'investor'].map((k) => (
      '<div class="verdict-card"><strong>' + esc(ROLE_LABEL[k]) + '</strong><p>' + esc(idea.verdicts[k] || '—') + '</p></div>'
    )).join('') + '</div>';
    const why = '<p>' + esc(idea.reason || idea.wedge || 'این ایده به دلیل ریسک یا رقابت از هفت‌گانه کنار گذاشته شد.') + '</p>' +
      (idea.wedge && idea.wedge !== idea.reason ? '<p><b>تمایز ممکن:</b> ' + esc(idea.wedge) + '</p>' : '') +
      '<p class="sheet-empty-note">' + (idea.tier === 'parked'
        ? 'این ایده وارد هفت‌گانه نشد؛ معماری، قیمت‌گذاری، سناریوی مالی و نقشه ۳۰ روزه برای آن تولید نشده است.'
        : 'این ایده در فهرست نیمه‌نهایی است؛ برای تبدیل به پرونده کامل باید فرض‌های ریسک‌دارش در پایلوت کوچک آزمایش شود.') + '</p>';
    return '<div class="sheet-content">' + sheetHero(idea, false) +
      sec('چرا این‌جا ایستاد؟', why) +
      sec('نگاه پنج نقش', verdicts) +
      sec('پروفایل امتیاز', scoreDetails(idea, true)) +
      sec('ترکیب مخازن', renderRepos(idea)) +
      '<p class="sheet-footnote">این پرونده خلاصه است. ایده‌های هفت‌گانه پرونده‌ی کامل با معماری، قیمت‌گذاری، سه سناریوی مالی و نقشه ۳۰ روزه دارند. «برآورد» بودن همه اعداد مالی در کل این داشبورد برقرار است.</p>' +
    '</div>';
  }
  function renderSheet(idea) {
    dom.sheetInner.innerHTML = sheetHeader(idea) + (idea.tier === 'top7' ? renderTop7Sheet(idea) : renderShortSheet(idea));
  }

  /* ======================================================================
     MODAL / SHEET BEHAVIOUR
     ====================================================================== */
  const reducedMotion = () => !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
  const detailCache = new Map();
  async function refreshDetail(id) {
    if (state.staticMode) return; // static GitHub Pages build: the embedded dataset is already complete
    try {
      const res = await fetch('/api/ideas/' + encodeURIComponent(id), { headers: { Accept: 'application/json' } });
      if (!res.ok) return;
      const fresh = await res.json();
      if (!fresh || fresh.id !== id) return;
      detailCache.set(id, fresh);
      const current = state.byId.get(id);
      // فقط اگر جزئیات تازه غنی‌تر از داده‌ی جاسازی‌شده بود، پرونده را بدون پرش اسکرول به‌روز کن
      if (!current || !state.sheetId || state.sheetId !== id) return;
      if (JSON.stringify(fresh) === JSON.stringify(current)) return;
      fresh._blob = searchBlob(fresh);
      state.byId.set(id, fresh);
      state.ideas = state.ideas.map((i) => (i.id === id ? fresh : i));
      const keepScroll = dom.ideaSheet.scrollTop;
      renderSheet(fresh);
      dom.ideaSheet.scrollTop = keepScroll;
    } catch (e) { /* داده‌ی جاسازی‌شده جایگزین امن است */ }
  }
  function openIdea(id, opts) {
    opts = opts || {};
    const idea = detailCache.get(id) || state.byId.get(id);
    if (!idea) return;
    clearTimeout(state.sheetTimer);
    if (!state.sheetId) state.sheetTrigger = opts.trigger || document.activeElement;
    state.sheetId = id;
    renderSheet(idea);
    dom.sheetBackdrop.hidden = false;
    dom.ideaSheet.hidden = false;
    dom.ideaSheet.setAttribute('aria-hidden', 'false');
    void dom.ideaSheet.offsetWidth;
    dom.sheetBackdrop.classList.add('is-open');
    dom.ideaSheet.classList.add('is-open');
    document.body.classList.add('sheet-open');
    dom.ideaSheet.scrollTop = 0;
    if (opts.updateUrl !== false && location.hash !== '#idea=' + encodeURIComponent(id)) {
      history.pushState({ idea: id }, '', '#idea=' + encodeURIComponent(id));
    }
    const focusTarget = $('.sheet-close', dom.ideaSheet);
    if (focusTarget) focusTarget.focus({ preventScroll: true });
    if (!detailCache.has(id)) refreshDetail(id);
  }
  function closeSheet(opts) {
    opts = opts || {};
    if (!state.sheetId && dom.ideaSheet.hidden) return;
    const trigger = state.sheetTrigger;
    state.sheetId = null;
    dom.ideaSheet.classList.remove('is-open');
    dom.sheetBackdrop.classList.remove('is-open');
    dom.ideaSheet.setAttribute('aria-hidden', 'true');
    document.body.classList.remove('sheet-open');
    if (opts.updateUrl !== false) history.replaceState(null, '', location.pathname + location.search);
    const finish = () => { dom.ideaSheet.hidden = true; dom.sheetBackdrop.hidden = true; };
    clearTimeout(state.sheetTimer);
    if (opts.immediate || reducedMotion()) finish();
    else state.sheetTimer = setTimeout(finish, 370);
    if (opts.restoreFocus !== false && trigger && trigger.isConnected) {
      try { trigger.focus({ preventScroll: true }); } catch (e) { /* noop */ }
    }
    state.sheetTrigger = null;
  }
  function handleHash() {
    const m = location.hash.match(/^#idea=(.+)$/);
    if (m) {
      let id = m[1];
      try { id = decodeURIComponent(id); } catch (e) { /* keep raw */ }
      if (state.byId.has(id)) { openIdea(id, { updateUrl: false, trigger: null }); return; }
    }
    closeSheet({ updateUrl: false, restoreFocus: false });
  }
  function trapFocus(e) {
    const sheet = dom.ideaSheet;
    const f = $$('a[href], button:not([disabled]), select, input, [tabindex]:not([tabindex="-1"])', sheet)
      .filter((el) => el.offsetParent !== null || el === document.activeElement);
    if (!f.length) { e.preventDefault(); sheet.focus(); return; }
    const first = f[0], last = f[f.length - 1];
    if (e.shiftKey && (document.activeElement === first || document.activeElement === sheet)) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  }
  function gotoSource(id, fromSheet) {
    if (fromSheet) closeSheet({ updateUrl: true, restoreFocus: false, immediate: true });
    let el = document.getElementById('src-' + id);
    if (!el || el.offsetParent === null) {
      dom.sourceSearch.value = '';
      renderSources();
      el = document.getElementById('src-' + id);
    }
    if (!el) { showToast('منبع ' + id + ' پیدا نشد.'); return; }
    requestAnimationFrame(() => {
      el.scrollIntoView({ behavior: reducedMotion() ? 'auto' : 'smooth', block: 'center' });
      el.classList.remove('is-flash');
      void el.offsetWidth;
      el.classList.add('is-flash');
      setTimeout(() => el.classList.remove('is-flash'), 2200);
    });
  }
  function showToast(msg) {
    dom.toast.textContent = msg;
    dom.toast.hidden = false;
    requestAnimationFrame(() => dom.toast.classList.add('is-visible'));
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => {
      dom.toast.classList.remove('is-visible');
      state.toastTimer = setTimeout(() => { dom.toast.hidden = true; }, 250);
    }, 5200);
  }
  function showShortcuts() {
    showToast('میان‌برها: / جست‌وجو در ماتریس · Esc بستن پرونده · Enter یا Space بازکردن کارت انتخاب‌شده · Tab حرکت بین لینک‌ها. برای فیلتر منابع، جست‌وجوی بخش «منابع» را به کار ببرید.');
  }
  const isTyping = (el) => !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable);

  function onDocClick(e) {
    const goto = e.target.closest('[data-goto-source]');
    if (goto) { gotoSource(goto.getAttribute('data-goto-source'), !!goto.closest('#ideaSheet')); return; }
    if (e.target.closest('[data-close-sheet]')) { closeSheet(); return; }
    const opener = e.target.closest('[data-open-idea]');
    if (opener) openIdea(opener.getAttribute('data-open-idea'), { trigger: opener });
  }
  function onDocKeydown(e) {
    if (e.key === 'Escape') {
      if (state.sheetId) { e.preventDefault(); closeSheet(); }
      else if (document.activeElement === dom.matrixSearch) dom.matrixSearch.blur();
      return;
    }
    if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      if (!isTyping(e.target) && !state.sheetId) {
        e.preventDefault();
        dom.matrixSearch.focus();
        dom.matrixSearch.scrollIntoView({ behavior: reducedMotion() ? 'auto' : 'smooth', block: 'center' });
      }
      return;
    }
    if (e.key === '?' && !isTyping(e.target) && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault(); showShortcuts(); return;
    }
    const activeOpener = e.target.closest ? e.target.closest('[data-open-idea]') : null;
    if ((e.key === 'Enter' || e.key === ' ') && activeOpener && activeOpener.tagName !== 'BUTTON' && activeOpener.tagName !== 'A') {
      e.preventDefault();
      openIdea(activeOpener.getAttribute('data-open-idea'), { trigger: activeOpener });
      return;
    }
    if (state.sheetId && e.key === 'Tab') trapFocus(e);
  }

  /* ======================================================================
     EVENTS, REVEAL, INIT
     ====================================================================== */
  function bindEvents() {
    dom.matrixSearch.addEventListener('input', () => { state.filters.search = dom.matrixSearch.value; renderMatrix(); });
    dom.matrixSort.addEventListener('change', () => { state.filters.sort = dom.matrixSort.value; renderMatrix(); });
    const pickFilter = (e, attr, key) => {
      const b = e.target.closest('[' + attr + ']');
      if (!b) return;
      state.filters[key] = b.getAttribute(attr);
      renderMatrixControls();
      renderMatrix();
    };
    dom.sectorFilters.addEventListener('click', (e) => pickFilter(e, 'data-filter-sector', 'sector'));
    dom.tierFilters.addEventListener('click', (e) => pickFilter(e, 'data-filter-tier', 'tier'));
    dom.clearFilters.addEventListener('click', () => {
      state.filters = { search: '', sector: 'all', tier: 'all', sort: 'rank' };
      dom.matrixSearch.value = '';
      renderMatrixControls();
      renderMatrix();
      dom.matrixSearch.focus();
    });
    dom.radarSelect.addEventListener('change', () => { state.radarId = dom.radarSelect.value; renderRadar(); });
    dom.econMetric.addEventListener('click', (e) => {
      const b = e.target.closest('[data-metric]');
      if (!b) return;
      state.econMetric = b.getAttribute('data-metric');
      renderEconomics();
    });
    dom.sourceSearch.addEventListener('input', renderSources);
    dom.printBtn.addEventListener('click', showShortcuts);
    dom.sheetBackdrop.addEventListener('click', () => closeSheet());
    document.addEventListener('click', onDocClick);
    document.addEventListener('keydown', onDocKeydown);
    window.addEventListener('popstate', handleHash);
  }

  function setupReveal() {
    const els = $$('.reveal');
    if (!('IntersectionObserver' in window) || reducedMotion()) {
      els.forEach((el) => el.classList.add('is-visible'));
      return;
    }
    state.revealObserver = new IntersectionObserver((entries, obs) => {
      entries.forEach((en) => {
        if (en.isIntersecting) { en.target.classList.add('is-visible'); obs.unobserve(en.target); }
      });
    }, { rootMargin: '0px 0px -6% 0px', threshold: 0.04 });
    els.forEach((el) => state.revealObserver.observe(el));
    // Safety: if something goes wrong, reveal everything after a short delay rather than leave blanks.
    setTimeout(() => els.forEach((el) => el.classList.add('is-visible')), 4000);
  }

  function setupScrollSpy() {
    const ids = ['opportunity', 'top7', 'economics', 'matrix', 'constraints', 'radar', 'sources'];
    const linkFor = {};
    $$('.topnav a').forEach((a) => { linkFor[a.getAttribute('href').slice(1)] = a; });
    const sections = ids.map((id) => document.getElementById(id)).filter(Boolean);
    if (!('IntersectionObserver' in window) || !sections.length) return;
    state.spyObserver = new IntersectionObserver((entries) => {
      entries.forEach((en) => {
        if (!en.isIntersecting) return;
        Object.keys(linkFor).forEach((k) => linkFor[k].classList.remove('is-active'));
        const a = linkFor[en.target.id];
        if (a) a.classList.add('is-active');
      });
    }, { rootMargin: '-35% 0px -55% 0px', threshold: 0 });
    sections.forEach((s) => state.spyObserver.observe(s));
  }

  function prepare() {
    const d = state.data;
    state.meta = d.meta;
    if (dom.liveDate) dom.liveDate.textContent = 'داده ' + faDate(state.meta.generated_at || state.meta.fx.date);
    state.ideas = d.ideas;
    state.top7 = d.ideas.filter((i) => i.tier === 'top7');
    state.byId = new Map(d.ideas.map((i) => [i.id, i]));
    state.sources = new Map((d.sources || []).map((s) => [s.id, s]));
    state.radar = d.radar || null;
    state.ideas.forEach((i) => { i._blob = searchBlob(i); });
    state.radarId = state.top7[0] ? state.top7[0].id : (state.ideas[0] && state.ideas[0].id);
    dom.radarSelect.innerHTML = state.ideas.map((i) => (
      '<option value="' + esc(i.id) + '">' + faInt(i.rank) + ' · ' + esc(i.title) + '</option>'
    )).join('');
    dom.radarSelect.value = state.radarId;
  }

  function renderAll() {
    renderHero();
    renderTicker();
    renderBar();
    renderScatter();
    renderRadar();
    renderInsights();
    renderTop7();
    renderEconomics();
    renderMatrixHead();
    renderMatrixControls();
    renderMatrix();
    renderConstraints();
    renderRadarSection();
    renderMethod();
    renderSources();
  }

  function showLoadError(err) {
    console.error('Dashboard load failed:', err);
    if (!dom.main) return;
    const box = document.createElement('div');
    box.className = 'load-error';
    box.setAttribute('role', 'alert');
    const span = document.createElement('span');
    span.textContent = 'بارگذاری داده‌های پژوهشی ناموفق بود. API داخلی /api/dashboard پاسخ نداد؛ لطفاً دوباره تلاش کنید.';
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.textContent = 'تلاش دوباره';
    btn.addEventListener('click', () => location.reload());
    box.appendChild(span); box.appendChild(btn);
    dom.main.prepend(box);
    $$('.reveal').forEach((el) => el.classList.add('is-visible'));
  }

  async function init() {
    cacheDom();
    try {
      // GitHub Pages export injects assets/data.js (window.__CAPITAL_DATA__); the Rust server has no such global.
      if (window.__CAPITAL_DATA__) {
        state.staticMode = true;
        state.data = window.__CAPITAL_DATA__;
      } else {
        const res = await fetch('/api/dashboard', { headers: { Accept: 'application/json' }, cache: 'no-store' });
        if (!res.ok) throw new Error('HTTP ' + res.status);
        state.data = await res.json();
      }
      prepare();
      renderGateBar();
      renderAll();
      bindEvents();
      setupReveal();
      setupScrollSpy();
      if (location.hash.indexOf('#idea=') === 0) handleHash();
    } catch (err) {
      showLoadError(err);
    }
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
