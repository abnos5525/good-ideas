# دفتر سرمایه ۲۰۲۷

داشبورد پژوهشی فارسی و راست‌چین برای مقایسهٔ ایده‌های کسب‌وکار دیجیتال با شواهد فنی و بازار ایران.

## ساختار

- `crawler/`: crawler ناهمگام Rust برای منابع عمومی، GitHub و خوراک‌ها.
- `app/`: سرور داشبورد و API با Rust و Axum.
- `pipeline/`: ابزار Rust برای اعتبارسنجی داده و ساخت نسخهٔ ایستای GitHub Pages.
- `research/data/`: snapshots، نتایج crawler و دادهٔ داشبورد.
- `app/assets/`: رابط فارسی، CSS، JavaScript و فونت Vazirmatn.

## ساخت و اجرای نسخهٔ ایستا

از ریشهٔ مخزن:

```powershell
cargo check --workspace
cargo run -p iran2027-crawler
cargo run -p capital-pipeline -- radar
cargo run -p capital-pipeline -- build
python scripts/build_report.py
cargo run -p capital-desk-2027 --manifest-path app/Cargo.toml
cargo run -p capital-pipeline -- export --out target/site-preview
```

خروجی پیش‌فرض pipeline در `site-rust/` ساخته می‌شود. ابزار برای جایگزینی پوشهٔ خروجی موجود، `--clean` را لازم دارد؛ پیش از استفاده از آن مطمئن شوید مسیر خروجی یک پوشهٔ تولیدشده است.

```powershell
cargo run -p capital-pipeline -- export --out site --clean --base /good-ideas/
```

## ساخت و اجرای سرور

```powershell
cargo run -p capital-desk-2027 --manifest-path app/Cargo.toml
```

سرور داده و assetها را هنگام کامپایل در binary قرار می‌دهد. برای دیدن دادهٔ جدید باید ابتدا دادهٔ داشبورد را بسازید و سپس سرویس را دوباره کامپایل کنید.

رادار ورودی `research/data/crawl_report.json` و snapshots زیر `research/data/live/` را می‌خواند و `radar.json`, `radar_state.json` و `radar_applied.json` را می‌سازد. برای بازسازی تاریخ‌محور در محیط توسعه می‌توان `--today YYYY-MM-DD` داد. خروجی پیش‌فرض به مسیر `research/data/` می‌نویسد.

## ایده‌پردازی روزانه

پس از رادار، `cargo run -p capital-pipeline -- ideate` حداکثر یک درخواست کوتاه به endpoint سازگار با OpenAI می‌فرستد و یک ایده را با پنج دیدگاه بررسی می‌کند. امتیاز نهایی با وزن‌های ثابت Rust محاسبه می‌شود؛ عبور از ۹٫۵ از ۱۰ به‌تنهایی کافی نیست: پرونده‌ی کامل، گیت ساخت، مخازن دارای مجوز قابل‌استفاده و دو شاهد تقاضا از دو دامنه‌ی مستقل لازم‌اند. اگر نامزد از همه‌ی این شرط‌ها و ضعیف‌ترین برنده بهتر باشد، Rust آن را خودکار جایگزین می‌کند و ایده‌ی قبلی را در کاتالوگ و تاریخچه نگه می‌دارد. نامزد بی‌شاهد یا ضعیف‌تر، سبد فعلی را تغییر نمی‌دهد. تازه‌های Show HN و Product Hunt برای ایده‌گرفتن وارد prompt می‌شوند، اما ستاره، امتیاز و کامنت به‌عنوان شاهد پرداخت تلقی نمی‌شوند.

برای برگرداندن یک ارتقا می‌توان `cargo run -p capital-pipeline -- rollback-idea --id ai-YYYYMMDD` و سپس فرمان‌های `build` و `export` را اجرا کرد. شناسه‌ی ارتقا در `research/data/ai_promotion_history.json` ثبت می‌شود.

برای اجرای مدل در GitHub Actions، `IDEA_API_KEY` را در Repository secrets و `IDEA_API_URL` (نشانی کامل `chat/completions`) و `IDEA_MODEL` را در Repository variables تنظیم کنید. بدون این تنظیم‌ها، خزش و انتشار عادی ادامه دارد و بخش ایده‌پردازی وضعیت «نیازمند تنظیم مدل» را ثبت می‌کند. این مرحله از یک درخواست مدل در هر اجرای روزانه استفاده می‌کند.

محتوای کاتالوگ از `pipeline/content.json` خوانده می‌شود و JSONهای قابل انتشار در `research/data/` ساخته می‌شوند. crawler نیز مسیر داده را از محل crate پیدا می‌کند و لازم نیست shell از پوشهٔ خاصی اجرا شود. workflow در `.github/workflows/daily-research.yml` روی push به `main`، زمان‌بندی روزانه و اجرای دستی کار می‌کند. خروجی Rust را در `site/` می‌سازد، برای حالت فعلی Pages کپی ریشه‌ای هم نگه می‌دارد و artifact را نیز برای منبع GitHub Actions منتشر می‌کند.

## مرزهای فعلی مهاجرت

سرور، crawler، ساخت رادار، محاسبه و ساخت JSONهای داشبورد و exporter اکنون crateهای Rust در یک workspace هستند. تولید گزارش Markdown هنوز در `scripts/build_report.py` انجام می‌شود. crawler و ساخت داشبورد نیاز به دسترسی شبکه/API دارند؛ دستورهای `--offline` فقط برای توسعه و بازسازی دادهٔ موجود‌اند.

رادار عمومی GitHub پیشنهاد می‌سازد. افزودن یا جایگزینی ایده و مخزن نیازمند تصمیم صریح ثبت‌شده است؛ اجرای crawler به‌تنهایی نباید سبد منتشرشده را عوض کند.
