<div dir="rtl">

<div align="center">

<a href="docs/brand/Logo.svg"><img src="docs/brand/Logo.png" width="240" alt="نشان روایت کمیک"></a>

# روایت کمیک (Revayat Comic)

**ترجمهٔ مانگا، مانهوا، مانهوای چینی و کمیک به فارسی، و تحویل CBZ یا PDF بی‌افت با اثبات دست‌نخوردگی نقاشی صفحه.**

[![وضعیت آزمون‌ها](https://img.shields.io/github/actions/workflow/status/KiaroSama/Revayat-Comic-Skill/ci.yml?branch=main&label=CI&style=flat-square&color=0369a1)](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml)
[![پوشش تابع‌ها](https://kiarosama.github.io/Revayat-Comic-Skill/coverage.svg)](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml)
[![بررسی اطلاعات محرمانه](https://img.shields.io/github/actions/workflow/status/KiaroSama/Revayat-Comic-Skill/gitleaks.yml?branch=main&event=push&label=Gitleaks&style=flat-square&color=be123c)](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/gitleaks.yml)
[![مجوز GPL نسخهٔ ۳ یا بالاتر](https://img.shields.io/badge/license-GPL--3.0-2563eb?style=flat-square)](LICENSE)
[![آخرین برچسب نسخه در گیت‌هاب](https://img.shields.io/github/v/tag/KiaroSama/Revayat-Comic-Skill?style=flat-square&color=ea580c)](#releases-and-tags)
[![آخرین انتشار گیت‌هاب](https://img.shields.io/github/v/release/KiaroSama/Revayat-Comic-Skill?style=flat-square&color=dc2626)](https://github.com/KiaroSama/Revayat-Comic-Skill/releases)
[![نسخهٔ ثابت Rust 1.100.1](https://img.shields.io/badge/Rust-1.100.1-8b5cf6?style=flat-square)](rust-toolchain.toml)
[![پلتفرم‌های پشتیبانی‌شده: لینوکس و ویندوز ۶۴ بیتی](https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%28x64%20%7C%20arm64%29-0891b2?style=flat-square)](.github/workflows/ci.yml)
[![نصب افزونه یا برنامهٔ خط فرمان](https://img.shields.io/badge/install-plugins%20%7C%20CLI%20binary-4f46e5?style=flat-square)](#نصب)
[![مستندات به انگلیسی و فارسی](https://img.shields.io/badge/docs-English%20%7C%20Persian-0284c7?style=flat-square)](README.md)
[![حجم مخزن در گیت‌هاب](https://img.shields.io/github/repo-size/KiaroSama/Revayat-Comic-Skill?style=flat-square&color=ca8a04)](#توسعه)
[![اجرا با Rust خالص بدون هیچ وابستگی پایتونی](https://img.shields.io/badge/runtime-pure%20Rust%20%7C%20zero%20Python-059669?style=flat-square)](#معماری)
[![گردش‌کار شش‌مرحله‌ای چندعاملی و ویرایش برش‌ها](https://img.shields.io/badge/workflow-6%20agents%20%7C%20crop%20edits-7c3aed?style=flat-square)](skills/revayat-comic/references/multi-agent-workflow.md)
[![راهنماهای لحن Humanizer ۴.۰ و فارسی همراه بسته](https://img.shields.io/badge/voice-Humanizer%204.0%20%7C%20Persian-b45309?style=flat-square)](skills/revayat-comic/references/voice/index.md)
[![حمایت مالی](https://img.shields.io/badge/Support-donations-d04a9a?style=flat-square)](#donate)

[English](README.md) · [فارسی](README.fa.md) · [مشخصات مهارت](skills/revayat-comic/SKILL.md) · [گردش‌کار شش‌مرحله‌ای](skills/revayat-comic/references/multi-agent-workflow.md) · [ویرایش نوشته‌های روی تصویر](skills/revayat-comic/references/fullpage-image-edit.md)

</div>

«روایت کمیک» یک ابزار خط فرمان خالص Rust (`revayat-comic`) همراه با مهارت عامل هوشمند برای ترجمهٔ کمیک و مانگا به فارسی روان است. این ابزار فایل‌های CBZ، CBR، PDF، پوشهٔ تصویر و تک‌صفحه را می‌خواند، پنل‌ها و حباب‌ها را پیدا می‌کند، برش‌های خوانا برای بازبینی متنی می‌سازد، متن اصلی را درون ماسک‌های کنترل‌شده پاک می‌کند، فارسی راست‌به‌چپ را با قلم وزیر حروف‌چینی می‌کند، صفحه را با دروازه‌های پیکسلی و چیدمان می‌سنجد و خروجی بی‌افت CBZ، PDF، پوشهٔ عکس یا DOCX دوزبانهٔ بازبینی تحویل می‌دهد.

## ویژگی‌های نسخهٔ ۲.۰

- بازنویسی کامل به Rust خالص با نسخهٔ ثابت `1.100.1` (`edition = "2024"` و `#![forbid(unsafe_code)]`) و حذف کامل پایتون، PyMuPDF، OpenCV و ابزارهای بیرونی unrar.
- خواندن، بررسی، رندر و ساخت PDF بی‌افت در Rust خالص با `lopdf`، `pdf-writer` و `hayro` به همراه کنترل بودجهٔ پیکسلی ماسک‌های شابلونی و Form XObject پیش از تخصیص حافظهٔ تصویر.
- پشتیبانی بومی و خالص Rust از آرشیو CBR (`rars`)، CBZ (`zip`) و فایل بازبینی DOCX راست‌به‌چپ (`quick-xml`).
- شکل‌دهی و راست‌به‌چپ‌سازی اصولی فارسی روی همهٔ سیستم‌عامل‌ها با `cosmic-text` (شکل‌دهی با HarfRust، ترتیب دوسویه با `unicode-bidi` و رندر با Swash) و قلم‌های وزیر همراه مخزن (`Regular`، `Medium` و `Bold`)، با حداقل فاصلهٔ سطر `1.38x`، پاک‌سازی کامل نقطه‌های جا‌مانده درون حباب و محافظ ضدتداخل متن.
- برای ویرایش نوشته‌های روی جلد، عنوان فصل و افکت‌های صوتی (`fullpage-prompt`)، اول حباب‌های گفت‌وگو را خالی کنید. نوشته را با تمام سایه‌ها و دورخط‌هایش ببرید و دور آن `120-240` پیکسل از تصویر را نگه دارید. برش را با متن اصلیِ بررسی‌شده و متن دقیق فارسی به مدل بدهید و نتیجهٔ تأییدشده را سر جای خودش برگردانید.
- گردش‌کار شش‌مرحله‌ای چندعاملی با قالب پرامپت آماده برای ترجمهٔ اولیه، صفحه‌آرایی، بازبینی، اعمال ترجمه، چک مجدد فایل و رفع اشکال، و بازبینی نهایی و تحویل، همراه با جست‌وجوی نام‌های رسمی شخصیت‌ها و اصطلاحات مجموعه پیش از شروع ترجمه.

## معماری

ورک‌اسپیس این مخزن چهارده crate زیر پوشهٔ `rust/` دارد:

- هسته‌های پایه: `hotcore-rs`، `pixcore-rs`، `maskcore-rs`، `textcore-rs`، `detectcore-rs`، `qacore-rs`، `cleancore-rs`، `layoutcore-rs` و `packcore-rs`.
- کتابخانه‌های دامنه: `revayat-ir` (وضعیت سند، برگه‌های ترجمه، واژه‌نامه، دسته‌بندی، ژورنال اتمی و لاگ UTF-8 بر پایهٔ UTC)، `revayat-io` (CBZ، CBR، PDF، پوشه و DOCX دوزبانه)، `revayat-vision` (تشخیص، ماسک، پاک‌سازی حباب، حروف‌چینی `cosmic-text`، سازندهٔ پرامپت تمام‌صفحه و QA سخت‌گیرانه) و `revayat-tools` (سرور MCP stdio و HTTP محلی، کلاینت OCR/ترجمهٔ امن با HTTPS Bearer، لینتر و واژه‌نامهٔ فارسی، نصاب تراکنشی و ابزار ارزیابی).
- باینری خط فرمان: `revayat-comic-cli` که در ویندوز در مسیر `bin/revayat-comic.exe` و در لینوکس در مسیر `bin/revayat-comic` ساخته می‌شود.

## پلتفرم‌های پشتیبانی‌شده

باینری‌های آمادهٔ انتشار و ماتریس CI این چهار هدف ۶۴ بیتی را پوشش می‌دهند:

</div>

| OS | Architecture | Target triple |
| --- | --- | --- |
| Linux | x64 | `x86_64-unknown-linux-gnu` |
| Linux | arm64 | `aarch64-unknown-linux-gnu` |
| Windows | x64 | `x86_64-pc-windows-msvc` |
| Windows | arm64 | `aarch64-pc-windows-msvc` |

<div dir="rtl">

هدف‌های ۳۲ بیتی و macOS به‌طور پیش‌فرض ساخته نمی‌شوند.

<a id="releases-and-tags"></a>

## انتشارها و برچسب‌ها

در نسخهٔ `2.5.3`، اگر اندازهٔ کاغذ PDF در یکی از بخش‌های ترجمه تغییر کرده یا حذف شده باشد، ادغام پیش از انتشار متوقف می‌شود. اگر برای پاک‌کردن حباب بریده‌شده نمونه‌ای در محدودهٔ مجاز پیدا نشود، می‌توان از ترمیم تأییدشده استفاده کرد. در صفحه‌های کوچک، نمای کلی می‌تواند برای شناسه‌های کوتاه حاشیهٔ بیشتری داشته باشد. [یادداشت انتشار](docs/release-notes.md)

در نسخهٔ `2.5.1` برنامه برای بررسی هم‌پوشانی، محدودهٔ حروف را از حاشیهٔ ترمیم جدا می‌کند. [راهنمای حروف‌چینی](skills/revayat-comic/references/lettering-workflow.md) توضیح می‌دهد چطور نوشتهٔ کنار یک جلوهٔ ژاپنی را بدون آسیب به خطوط اصلی پاک کنید. ساخت ماسک و پاک‌سازی هم مرز حباب را در محدودهٔ یکسانی می‌سنجند. سه فرمان افزونه با ابزار خط فرمان هماهنگ شدند و نشان پوشش آزمون‌ها آخرین درصد ثبت‌شده در گیت‌هاب را می‌خواند.

نسخهٔ `2.5.0` [نشان رسمی روایت کمیک](docs/brand/Logo.svg) را در فایل اجرایی لینوکس و ویندوز دارد. در ویندوز این نشان در فایل اکسپلورر هم دیده می‌شود. بعد از بررسی امضای بسته، دستور `revayat-comic doctor --json` را اجرا کنید. مقدار `logo_sha256` باید با هش SHA-256 فایل `docs/brand/Logo.png` در همان بسته یکی باشد.

‏⁧در نسخهٔ `2.1.11`، [برگهٔ ترجمه](skills/revayat-comic/references/worksheet-translation.md) نام‌های جایگزین و شکل‌های تأییدشدهٔ فارسی را هم نشان می‌دهد. اگر آلیس بگوید «سلام»، لازم نیست نامش را در ترجمه بیاورید. اگر نامش در دیالوگ آمده باشد، برنامه ترجمه را با واژه‌نامه می‌سنجد.⁩

‏⁧در نسخهٔ `2.1.10`، فرمان `review-docx` فایل Word قبلی را جایگزین نمی‌کند. [گزارش خروجی](skills/revayat-comic/references/native-documents.md#export-an-editable-word-companion) برای فصل و فایل Word دو هش جداگانه دارد. برای هر بازبینی نام تازه‌ای انتخاب کنید. اگر کمیک و فایل Word را با هم خروجی می‌گیرید، اول از فایل ویرایش‌شده یک کپی بگیرید.⁩

‏⁧در نسخهٔ `2.1.9`، تغییر شیوهٔ پایان سطرها دیگر باعث حذف پاسخ برگه نمی‌شود. یادداشت بازبین از متن ترجمه جدا می‌ماند و `worksheet status --pages` فقط صفحه‌های انتخابی را بررسی می‌کند. اگر ادغام نیمه‌کاره ماند یا پوشهٔ پاسخ‌ها را جابه‌جا کردید، [راهنمای بازیابی برگه‌ها](skills/revayat-comic/references/recovery.md#interrupted-worksheet-merge) را بخوانید.⁩

‏⁧در نسخهٔ `2.1.8`، هر ۱۱ مرحله در Antigravity خوانده می‌شود. هنگام کپی کردن مهارت، پوشهٔ [راهنماها](skills/revayat-comic/references/) را هم کنار آن نگه دارید. [سرور محلی MCP](integrations/mcp.md) درخواست‌های گروهی را طبق نسخهٔ `2025-03-26` می‌پذیرد و خطای درخواست را جدا از نتیجهٔ اجرای ابزار گزارش می‌دهد.⁩

‏⁧نسخهٔ `2.1.7` ترتیب و تعداد صفحه‌ها و اندازهٔ کاغذ ثبت‌شده برای PDF را بررسی می‌کند. تأیید PDF و CBZ به هش کل فایل نیاز دارد. جهت اسکن دست‌نخورده را می‌توان از روی خود صفحه بررسی کرد. اگر اسکن اصلیِ یک PDF یا صفحهٔ پردازش‌شده در دسترس نباشد، برنامه هشدار می‌دهد که نتوانسته جهت اسکن را تأیید کند. خروجی همچنان می‌تواند از سایر بررسی‌ها بگذرد. [راهنمای بازیابی اطلاعات خروجی](skills/revayat-comic/references/native-documents.md#checking-a-delivery)⁩

‏⁧در نسخهٔ `2.1.6`، چرخش و آینه‌سازی ثبت‌شده در عکس دوربین هنگام پردازش و ساخت PDF اعمال می‌شود. در CBZ و پوشهٔ خروجی، بایت‌های صفحهٔ دست‌نخورده حفظ می‌شوند. اگر پسوند یک اسکن اشتباه باشد، برنامه قالب واقعی آن را تشخیص می‌دهد. [راهنمای اسکن و بازیابی](skills/revayat-comic/references/native-documents.md#camera-scans)⁩

‏⁧در این نسخه، اگر پوشهٔ خروجی را جابه‌جا کنید، برنامه محتوای آن را با سابقهٔ همان فصل می‌سنجد. اگر ذخیرهٔ کمیک و فایل Word قطع شد، همان دستور را دوباره اجرا کنید. در متن فارسی، رقم‌های عبارت علمی یک‌جا تبدیل می‌شوند و نام فایل‌ها دست‌نخورده می‌ماند. [راهنمای نصب کوپایلت، هرمس و بقیهٔ برنامه‌ها](install/README.md)⁩

‏⁧در نسخهٔ `2.1.5`، کمیک و فایل Word همراهش با هم ذخیره می‌شوند. بررسی پوشهٔ خروجی تغییرات `ComicInfo.xml` را تشخیص می‌دهد. برای بایگانی فایل TIFF ممیز شناور، اگر صفحه دست‌نخورده است، با کیفیت پیش‌فرض صفر یک پیش‌نویس CBZ یا پوشهٔ صفحات بسازید. اگر نسخهٔ حروف‌چینی‌شده یا پاک‌سازی‌شده‌ای وجود داشته باشد، همان نسخه در خروجی می‌آید. پاک‌سازی، حروف‌چینی و تحویل تأییدشده به نمونه‌های صحیح ۸ یا ۱۶ بیتی نیاز دارند.⁩

‏⁧بررسی سخت‌گیرانه، خوانایی حروف را با توجه به دورخطی که در تصویر نهایی دیده می‌شود می‌سنجد. هر دو فرمان ویرایش فارسی، نام فایل، نشانی وب و ایمیل، شناسهٔ نسخه و کد را عیناً نگه می‌دارند و رقم‌های متن را طبق شیوهٔ انتخاب‌شده می‌نویسند. [راهنمای تحویل و بازیابی](skills/revayat-comic/references/recovery.md)⁩

‏⁧نسخهٔ `2.1.4` خطای بررسی سخت‌گیرانهٔ دورخط‌های چرخیده را رفع می‌کند و فاصلهٔ سطرهای دستیِ دورخط‌دار را با فضای موجود تنظیم می‌کند. هنگام فارسی‌کردن رقم‌ها، نام فایل و شناسهٔ نسخه مثل `1.2.3+build.17` دست‌نخورده می‌ماند و رقم‌های بازه‌هایی که با نماد علمی نوشته شده‌اند، یکدست می‌شوند. اگر نسخه‌ای قدیمی متن سند را تغییر داده، عبارت اصلی را از برگهٔ ترجمهٔ معتبر برگردانید و مراحل پردازش را دوباره اجرا کنید. [راهنمای بازیابی](docs/reviews/2026-12-03-recheck.md#exact-technical-literals-in-persian-text)⁩

‏⁧فایل ZIP را برای سیستم ۶۴ بیتی خود انتخاب کنید. این بسته در لینوکس برنامهٔ `revayat-comic` و در ویندوز برنامهٔ `revayat-comic.exe` را دارد. [انتشارهای گیت‌هاب](https://github.com/KiaroSama/Revayat-Comic-Skill/releases) · [برچسب‌های کد منبع](https://github.com/KiaroSama/Revayat-Comic-Skill/tags)⁩

### ‏⁧بررسی امضای انتشار⁩

‏⁧فایل ZIP مناسب سیستم خود، امضای `.zip.sig` آن و فایل‌های `publisher-key.pem`، `SHA256SUMS` و `SHA256SUMS.sig` را از همان انتشار بگیرید. دستورهای OpenSSL را در پوشهٔ دانلود، در PowerShell یا Bash اجرا کنید.⁩

</div>

```sh
openssl pkey -pubin -in publisher-key.pem -outform DER -out publisher-key.der
openssl dgst -sha256 publisher-key.der
```

<div dir="rtl">

‏⁧اثر انگشت کلید عمومی باید `bf9c3a3c5117f4bf82749dd587657b51acb22534c2b61d11c774ba3a5a0d4415` باشد. آن را با مقدار `public_key_sha256` در پروندهٔ ناشر از نسخه‌ای مطمئن از مخزن مقایسه کنید. [پروندهٔ ناشر](docs/signing/publisher.json)⁩

‏⁧در این مثال نام فایل‌های نسخهٔ `2.5.3` برای لینوکس x64 آمده است. نام فایل ZIP و امضای آن را مطابق نسخه‌ای که دانلود کرده‌اید جایگزین کنید.⁩

</div>

```sh
openssl dgst -sha256 -verify publisher-key.pem -signature SHA256SUMS.sig SHA256SUMS
openssl dgst -sha256 -verify publisher-key.pem -signature revayat-comic-v2.5.3-linux-x64.zip.sig revayat-comic-v2.5.3-linux-x64.zip
openssl dgst -sha256 revayat-comic-v2.5.3-linux-x64.zip
```

<div dir="rtl">

‏⁧وقتی هر دو امضا تأیید شد و مقدار SHA-256 فایل ZIP با سطر همان فایل در `SHA256SUMS` مطابقت داشت، ZIP را باز کنید. در ویندوز، اعتبارسنجی ناشر در Authenticode به اعتماد صریح به همان گواهی خودامضا نیاز دارد.⁩

## نصب

### پیش‌نیازها

- اگر از افزونه استفاده می‌کنید، برنامه را در `PATH` بگذارید. برای اجرای مثال‌های پایین، آن را در پوشهٔ `bin/` در ریشهٔ مخزن بگذارید.
- ‏⁧برای اجرای دستورهای نمونه در ویندوز از PowerShell ۷ (`pwsh`) و در لینوکس از Bash استفاده کنید.⁩

### نصب افزونه

‏⁧برای نصب مهارت، [بستهٔ قابل‌حمل یا بستهٔ مخصوص Antigravity](install/README.md#choose-a-release-file) را بگیرید و برنامهٔ `revayat-comic` را با همان نسخه در `PATH` بگذارید. بستهٔ قابل‌حمل را می‌توانید در Kiro به‌عنوان Power باز کنید. تنظیمات محلی OpenCode هم در همین بسته است. برای نصب و حذف افزونه، راهنمای [هرمس](.hermes-plugin/INSTALL.md) یا [پای](.pi/extensions/INSTALL.md) را بخوانید.⁩

‏⁧برای Claude Desktop در ویندوز، فایل `.mcpb` متناسب با پردازندهٔ خود را بگیرید. برنامهٔ خط فرمان در همین فایل است. امضای بسته و هش آن را با نام دقیق فایل طبق روش بالا بررسی کنید. برای اتصال به برنامه‌ای که از قبل نصب کرده‌اید، [راهنمای تنظیمات محلی](integrations/mcp.md) را ببینید.⁩

‏⁧برای نصب در GitHub Copilot، اول `copilot plugin marketplace add KiaroSama/Revayat-Comic-Skill` و بعد `copilot plugin install revayat-comic@revayat-comic-skill` را اجرا کنید.⁩

‏⁧در هرمس، افزونه را با `hermes plugins install KiaroSama/Revayat-Comic-Skill --no-enable` نصب کنید. بعد از بررسی، با `hermes plugins enable revayat-comic` فعالش کنید.⁩

‏⁧[راهنمای نصب](install/README.md#install-a-plugin) روش نصب در کدکس، کرسر، جمنای، کیمی، موس، پی، اوپن‌کد، Mistral Vibe و OpenClaw را توضیح می‌دهد. برای Cline Core، VT Code، OpenHands، Goose و Command Code می‌توانید از [یک پوشهٔ مشترک](install/README.md#shared-agent-plugins-directory) استفاده کنید. [نصب‌کنندهٔ مستقل](install/README.md#standalone-destinations) ۲۲ نام را می‌شناسد. برای هر برنامه فقط یک روش را انتخاب کنید.⁩

در Claude Code:

</div>

```text
/plugin marketplace add KiaroSama/Revayat-Comic-Skill
/plugin install revayat-comic@revayat-comic-skill
```

<div dir="rtl">

### ساخت از سورس

‏⁧نگه‌دارندگان پروژه ساخت و بررسی را با Rust نسخهٔ `1.100.1` در [گردش‌کار CI](https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows/ci.yml) انجام می‌دهند. پس از پایان موفق آن، خروجی `revayat-comic-bin-<platform>` را برای سیستم خود بگیرید. برای نصب معمول، فایل ZIP امضاشده را از [انتشارهای گیت‌هاب](https://github.com/KiaroSama/Revayat-Comic-Skill/releases) دانلود کنید.⁩

‏⁧اگر می‌خواهید برنامه را مستقل بسازید، از یک نسخهٔ تازه از مخزن، Rust نسخهٔ `1.100.1` و پیونددهندهٔ سیستم استفاده کنید. در ویندوز، ابزارهای ساخت MSVC را نصب کنید. دستور زیر را در ریشهٔ مخزن با PowerShell ۷ یا Bash اجرا کنید تا برنامه در `bin/` نصب شود.⁩

</div>

```sh
cargo install --path rust/revayat-comic-cli --locked --root . --no-track
```

<div dir="rtl">

‏⁧پس از قرار گرفتن برنامه در `bin/`، در ویندوز `.\bin\revayat-comic.exe doctor --json` یا در لینوکس `./bin/revayat-comic doctor --json` را اجرا کنید. امضای انتشار عمومی در گردش‌کار محافظت‌شدهٔ GitHub Actions انجام می‌شود.⁩

### راهنماهای لحن همراه بسته

‏⁧چهار راهنمای نوشتار محلی در پوشهٔ `skills/revayat-comic/references/voice/` قرار دارند.⁩

- `persian` برای گفت‌وگو، روایت، زیرنویس، افکت صوتی و متن فارسی (`revayat-comic voice lint` و `revayat-comic voice lookup`).
- ‏⁧راهنمای `persian-writing` برای انتخاب لحن گفت‌وگو و نگارش فارسی است. هنگام ترجمه از آن در کنار `persian` استفاده کنید.⁩
- `humanizer` نسخهٔ `4.0.0` (`revayat-comic:humanizer`) برای ویرایش متن‌های انگلیسی.
- `great-russian` (`revayat-comic:great-russian`) برای متن‌های روسی در صورت نیاز.

برای مجوز و شناسهٔ نسخهٔ بالادستی هرکدام [فهرست راهنماهای لحن](skills/revayat-comic/references/voice/index.md) را ببینید.

## استفاده

برای دیدن دستگاه پردازش، دستور `revayat-comic doctor --json` را اجرا کنید. از نسخهٔ ۲٫۵، برنامه برای پردازش پیکسلی تصاویر بزرگ به‌طور خودکار از کارت گرافیک سازگار با Vulkan استفاده می‌کند. اگر کارت سازگار در دسترس نباشد، کار روی پردازندهٔ مرکزی ادامه می‌یابد.

برای اجرای کامل روی پردازندهٔ مرکزی، گزینهٔ `--cpu-only` را پیش از نام فرمان بگذارید یا متغیر محیطی `REVAYAT_DEVICE=cpu` را برای همان فرایند تنظیم کنید. این گزینه برای فرمان `serve` هم کار می‌کند.

```bash
revayat-comic --cpu-only doctor --json
revayat-comic --cpu-only detect --doc work/comic.json
```

### دستورهای خط لوله

دستور `import` فایل `comic.json` را می‌سازد و صفحه‌های اصلی را در پوشهٔ `pages/` می‌گذارد. مرحله‌های بعد فایل‌های جداگانه می‌نویسند و به صفحه‌های اصلی دست نمی‌زنند.

ویندوز (PowerShell ۷):

</div>

```powershell
.\bin\revayat-comic.exe import chapter.cbz --out .\work --direction rtl
.\bin\revayat-comic.exe detect --doc .\work\comic.json
.\bin\revayat-comic.exe mask --doc .\work\comic.json
.\bin\revayat-comic.exe crops --doc .\work\comic.json
.\bin\revayat-comic.exe worksheet build --doc .\work\comic.json --worksheets .\work\worksheets
```

<div dir="rtl">

پس از پر کردن برگه‌های ترجمه (دستی یا با گردش‌کار شش‌مرحله‌ای):

</div>

```powershell
.\bin\revayat-comic.exe worksheet merge --doc .\work\comic.json --worksheets .\work\worksheets
.\bin\revayat-comic.exe glossary check --doc .\work\comic.json
.\bin\revayat-comic.exe falint check --doc .\work\comic.json
.\bin\revayat-comic.exe mask --doc .\work\comic.json
.\bin\revayat-comic.exe clean --doc .\work\comic.json
.\bin\revayat-comic.exe typeset --doc .\work\comic.json
.\bin\revayat-comic.exe qa check --doc .\work\comic.json --strict
.\bin\revayat-comic.exe export --doc .\work\comic.json --out .\work\chapter-fa.cbz
.\bin\revayat-comic.exe qa package --doc .\work\comic.json --package .\work\chapter-fa.cbz
```

<div dir="rtl">

دستور `export` قالب را از مسیر خروجی تشخیص می‌دهد: فایل `.cbz`، فایل `.pdf` یا پوشه.

‏⁧برای نگه‌داشتن دو PDF پاک‌سازی بدون افت، ابتدا `clean --capture-editions --bubbles-only` را اجرا کنید و با `--cleanup-edition balloons` خروجی بگیرید. بعد از پاک‌سازی کامل با `clean --capture-editions`، PDF دوم را با `--cleanup-edition all-lettering` ذخیره کنید. هر دو PDF را با `qa package` بررسی کنید و کنار نسخهٔ ترجمه‌شده نگه دارید.⁩

دستورهای دیگر:

- `fullpage-prompt --doc <comic.json> --page <id>`: اطلاعات صفحه را برای ویرایش برش‌ها در خروجی استاندارد می‌نویسد. مدل پیش‌فرض `antigravity/gemini-3.1-flash-image` است.
- `review-docx --doc <comic.json> --out <review.docx>`: خروجی فایل Word دوزبانهٔ بازبینی با جهت راست‌به‌چپ.
- `watermark --doc <comic.json> ...`: مشخص‌کردن کادر دقیق واترمارک مجاز برای حذف.
- `batch plan|merge|status`: تقسیم فصل‌های بلند به بخش‌های موازی و ادغام امن.
- `voice lint <file> --check --style` نگارش فارسی را بررسی می‌کند و `voice lookup <text>` واژه‌نامه را جست‌وجو می‌کند. `falint` و `voice lint` به‌طور پیش‌فرض اعداد متن ترجمه‌شده را با ارقام فارسی می‌نویسند. برای ارقام لاتین از `--digits latin` و برای حفظ شکل فعلی ارقام از `--digits keep` استفاده کنید.
- `serve --stdio` سرور MCP را راه می‌اندازد. برای HTTP محلی، `REVAYAT_HTTP_TOKEN` را تنظیم کنید و `serve --http 127.0.0.1:8765` را اجرا کنید.
- برای مقایسهٔ متن بدون تغییر فایل از `ocr --verify` استفاده کنید. با تغییر زمینه، برنامه پیش‌نویس ترجمه را دوباره بررسی می‌کند. دستور `clean --provider openai` صفحهٔ کامل و ماسک ترمیم را به سرویس می‌فرستد و به اجازهٔ صاحب اثر نیاز دارد. برای ترمیم محلی از `--external-dir` استفاده کنید. [راهنمای سرویس‌های اختیاری](rust/revayat-comic-cli/README.md#optional-provider-checks)
- `install` و `eval`: نصب تراکنشی مهارت و ارزیابی با نمونه‌های ساختگی.

### گردش‌کار شش‌مرحله‌ای چندعاملی

برای ترجمهٔ کامل فصل‌ها، راهنمای [references/multi-agent-workflow.md](skills/revayat-comic/references/multi-agent-workflow.md) شش نقش مشخص دارد:

۱. ترجمهٔ اولیه: جست‌وجوی نام‌های رسمی شخصیت‌ها و اصطلاحات مجموعه پیش از شروع، و ترجمه به فارسی گفتاری روان.
۲. صفحه‌آرایی: تنظیم سطرشکن، نشانه‌گذاری، مقیاس قلم و ناحیه‌های ویرایش روی تصویر.
۳. بازبینی: تطبیق دقیق با برش‌های اصلی، یکدستی واژه‌نامه و سلامت نگارشی.
۴. اعمال ترجمه: ادغام برگه‌ها، اجرای `clean` و `typeset` و نشاندن برش‌های تأییدشده در جای اصلی خود روی صفحه.
۵. چک مجدد فایل و اصلاح مشکلات: بازبینی چشمی همهٔ صفحه‌ها، اجرای `qa check --strict` و رفع یک‌جای همهٔ ایرادها.
۶. بازبینی نهایی و تحویل: ساخت خروجی بی‌افت CBZ و PDF و تایید بسته با `qa package`.

### لاگ‌های اجرا

دستورهای خط لوله جزئیات اجرا و وضعیت خروج را با کدگذاری UTF-8 در `logs/revayat-comic_YYYY-MM-DD_HH-mm-ss_UTC.log` می‌نویسند. پوشهٔ `logs/` کنار `bin/` قرار می‌گیرد. اگر برنامه در پوشه‌ای با نام دیگری باشد، `logs/` کنار خود برنامه ساخته می‌شود. پیش از پیوست‌کردن گزارش اجرا به گزارش خطا، محتوایش را مرور کنید.

## مستندات

- [SKILL.md](skills/revayat-comic/SKILL.md): گردش‌کار کامل عامل و جدول کدهای QA
- [references/multi-agent-workflow.md](skills/revayat-comic/references/multi-agent-workflow.md): نقش‌های شش‌مرحله‌ای و قالب پرامپت‌ها
- [references/fullpage-image-edit.md](skills/revayat-comic/references/fullpage-image-edit.md): ویرایش برش‌ها و ترمیم لبه‌ها پس از خالی‌کردن حباب‌ها
- [references/translation-policy.md](skills/revayat-comic/references/translation-policy.md): اصول ترجمه، لحن گفتاری و واژه‌نامه
- [references/persian-typesetting.md](skills/revayat-comic/references/persian-typesetting.md): راست‌به‌چپ، فاصلهٔ سطر و جاسازی در حباب
- [references/detection.md](skills/revayat-comic/references/detection.md): آستانه‌های تشخیص و اصلاح دستی نواحی
- [references/artwork-preservation.md](skills/revayat-comic/references/artwork-preservation.md): ماسک‌ها، سطوح پاک‌سازی و QA پیکسلی
- [references/sound-effects.md](skills/revayat-comic/references/sound-effects.md) و [references/sfx-glossary.md](skills/revayat-comic/references/sfx-glossary.md): مدیریت و واژه‌نامهٔ افکت‌های صوتی
- [references/serving.md](skills/revayat-comic/references/serving.md): سرور MCP و HTTP محلی
- [references/recovery.md](skills/revayat-comic/references/recovery.md): ژورنال اتمی خروجی و بازیابی
- [AGENTS.md](AGENTS.md): راهنمای توسعهٔ مخزن برای عامل‌ها

## توسعه

‏⁧برای بررسی محلی، `cargo fmt --all --check` و `git diff --check` را اجرا کنید. ساخت، بررسی با Clippy و آزمون‌ها در GitHub Actions اجرا می‌شوند. هنگام بازبینی، نام شاخهٔ موردنظر را به‌جای `main` بگذارید.⁩

</div>

```powershell
gh workflow run ci.yml --ref main -f compare_release=true
```

‏⁧در لینوکس x64، آزمون‌ها باید بیش از ۸۵ درصد تابع‌های کل پروژه را اجرا کنند. گزارش CI پوشش خط‌ها و تابع‌ها را جداگانه نشان می‌دهد. با هر بار اجرای آزمون‌ها روی شاخهٔ `main`، فقط [نشان پوشش](https://kiarosama.github.io/Revayat-Comic-Skill/coverage.svg) روی GitHub Pages منتشر می‌شود. شناسهٔ کامیت آزمایش‌شده در توضیحات فایل SVG آمده است. نصب و حذف افزونهٔ OpenHands هم در هر دو سطح کاربر و پروژه بررسی می‌شود.⁩

<div dir="rtl">

‏⁧آزمون‌ها از نمونه‌های ساختگی استفاده می‌کنند. گردش‌کار CI هر چهار هدف ۶۴ بیتی لینوکس و ویندوز را می‌سنجد و نسخهٔ مانیفست‌های افزونه را بررسی می‌کند. گردش‌کارهای جداگانه CodeQL، Gitleaks، Semgrep و بررسی وابستگی‌ها را اجرا می‌کنند.⁩

‏⁧گردش‌کار [ممیزی وابستگی‌ها](.github/workflows/dependency-audit.yml) فرمان `cargo audit --deny yanked` را روی `Cargo.lock` اجرا می‌کند و در صورت وجود نسخهٔ پس‌گرفته‌شده خطا می‌دهد. دو وابستگی دیگر نگهداری نمی‌شوند و برای هیچ‌کدام نسخهٔ اصلاح‌شده‌ای معرفی نشده است.⁩

‏⁧در ویندوز، `rars 0.13.5` حتی با غیرفعال بودن امکانات پیش‌فرض به [`chrono 0.4.46`](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) وابسته است. پیش از جایگزینی این کتابخانه باید خواندن فایل‌های RAR را بررسی کرد.⁩

‏⁧برای حروف‌چینی فارسی هنوز از `ttf-parser 0.25.1` استفاده می‌شود. این وابستگی از `fontdb 0.23` می‌آید که `cosmic-text 0.19.0` به آن نیاز دارد. نسخهٔ `fontdb 0.24.0` این وابستگی را حذف کرده است. [هشدار RustSec](https://rustsec.org/advisories/RUSTSEC-2026-0192.html)⁩

## نویسنده

نویسنده: Kiaro Sama
گیت‌هاب: https://github.com/KiaroSama

## مجوز

حق نشر متعلق به Kiaro Sama. منتشرشده تحت [پروانهٔ عمومی همگانی گنو نسخهٔ ۳ یا بالاتر (GPL-3.0-or-later)](LICENSE).

<a id="donate"></a>

## حمایت مالی

اگر این پروژه به کارتان آمد، حمایت شما مایهٔ قدردانی است.

</div>

| Currency | Network | Address |
| --- | --- | --- |
| Bitcoin (BTC) | Bitcoin | `bc1qmth5m03pu5hujw5xw5jmywam3jj3sqwqupesdt` |
| USDT, BNB, USDC, etc. | BEP20 | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
| USDT, TRX, USDC, etc. | TRC20 | `TWBA3xFTqgZAeAYMxqo85xWnzvty3DcAhw` |
| Ethereum (ETH) | ERC20 | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
| TON | TON | `UQCN8Umo_OfOWqImZetQsrNStPcmLkMAKajFyiCOhso23NDb` |
| Litecoin (LTC) | LTC | `ltc1qntqnnrunadurnw4cshv3qgspywrueyyeyngwuy` |
| Solana (SOL) | Solana | `7B2wkczUjmkDhETwQuknBL8sUsbuV7nErxc317TmQuwR` |
| Polygon (POL) | Polygon | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
