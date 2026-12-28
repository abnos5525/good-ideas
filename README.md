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

## مرزهای فعلی مهاجرت

سرور، crawler و exporter اکنون crateهای Rust در یک workspace هستند. منطق اصلی ساخت ایده‌ها و امتیازها و تولید رادار هنوز در `scripts/build_data.py` و `scripts/build_radar.py` است؛ گزارش Markdown هم در `scripts/build_report.py` ساخته می‌شود. تا زمان انتقال و جایگزینی این مراحل، pipeline پژوهش هنوز یکپارچه و تماماً Rust نیست.

رادار عمومی GitHub پیشنهاد می‌سازد. افزودن یا جایگزینی ایده و مخزن نیازمند تصمیم صریح ثبت‌شده است؛ اجرای crawler به‌تنهایی نباید سبد منتشرشده را عوض کند.
