# Sunline v2.1.1 (engine VIctory-NVIDIA v2026.11.30.02, patch p14)

**Download `Sunline-v2.1.1.zip`, extract it anywhere (an SSD is best), open `Sunline.exe`, choose your game folder, press PLAY.** Nothing is downloaded at the first start: Microsoft's D3D12 runtime, NVIDIA's DLSS / frame generation files, AMD FSR 3 and MFG Unlocker are in the zip (see `THIRD-PARTY-NOTICES.txt`).


### New in this update (engine patch p14)
- **Engine updated to VIctory-NVIDIA v2026.11.30.02** (519 changes since the last one), among them:
  - indoor light on NVIDIA: the particle light atlas runs as local waves (the author measured indoor scenes at 26-31 fps instead of 4-8);
  - hardware ray tracing on the card's RT cores (DXR 1.1, experimental, off by default);
  - many shader fixes (loops with a fixed count, misaligned buffer reads, white dots in shadows, interior stalls);
  - native output at 2560x1440, and the old shader cache is rebuilt once at the first start.
- **Presets menu (new):** one click sets the game and engine for your card. *Weak cards* (6-8 GB: Series S 960x540, DLSS Performance, no reflection estimate, 60 fps), *Performance*, *Balanced*, *Quality*, and *Ultra* (Quality with real ray tracing, experimental). Every preset except Ultra uses the light estimate instead of ray tracing. Frame generation is picked for your card (DLSS on RTX 40/50, FSR 3 on older cards).
- **Engine speed set (new, on):** the set the engine's author measured on 2026-11-30 (more work kept on the card, fewer waits, lighter compares): 15.7 fps to 17.4-18.4 there, dips 12.7-15.7 instead of 8.8-10.
- **New switches (off, under Advanced > Patches):**
  - *Map streamed memory in one go:* worst frame while the world streams 170-210 ms instead of 300-555 in the author's runs.
  - *Real ray tracing on the card* (experimental: slower, may flicker).
  - *Leave shader writes on the card by memory class* (like Whiplash's GPU_RESIDENT; about +1 fps, but faces and hair can break).
  - From Whiplash: *remake tables after cut lists* and *exact shared-texture reads* (for wrong textures or stale lighting), and *spare card blocks by budget*.
  - *Clean broken colour values* (NaN scrub) stays on.
- **Launcher:** uses the engine's new start script (`play-nvidia.ps1`); MFG Unlocker still comes with Sunline and nothing is fetched.
- Whiplash fixes not taken: most already exist in the engine in another form, or need parts of Whiplash's own engine (its light system and shader compiler).

### Measured on an RTX 4070 Ti / Ryzen 7 7700X / 32 GB (p13)
Menus 120 fps. In the heaviest places about 15-22 fps rendered (frame generation doubles what is shown). The limit is the CPU preparing each frame, not the graphics card. p14 numbers will be added after testing.

Experimental. No game files are included: you need your own copy of the game.

---

**حمّل `Sunline-v2.1.1.zip`، فكّه في أي مكان (الأفضل على SSD)، افتح `Sunline.exe`، اختر مجلد اللعبة، واضغط تشغيل.** كل الملفات داخل الملف المضغوط، وما يحتاج يحمّل شي أول مرة.


### الجديد في هالتحديث (إصلاحات p14)
- **المحرك محدّث إلى VIctory-NVIDIA v2026.11.30.02** (519 تعديل)، منها:
  - إصلاح الإضاءة داخل المباني على NVIDIA (صاحب المحرك قاس الأماكن الداخلية 26-31 فريم بدل 4-8)؛
  - تتبع أشعة حقيقي على أنوية RT في الكرت (تجريبي، مطفي افتراضيًا)؛
  - إصلاحات شيدرات كثيرة (نقط بيضا في الظل، تعليق داخل المباني، وغيرها)؛
  - كاش الشيدرات القديم ينبني من جديد مرة وحدة أول تشغيل.
- **قائمة إعدادات جاهزة (جديد):** ضغطة وحدة تضبط اللعبة والمحرك حسب كرتك: *كروت ضعيفة* (6-8 جيجا)، *الأداء*، *متوازن*، *الجودة*، و*ألترا* (الجودة مع تتبع أشعة حقيقي، تجريبي). كل الخيارات غير ألترا تستخدم الإضاءة التقديرية بدل تتبع الأشعة، وتوليد الإطارات ينضبط حسب كرتك.
- **حزمة السرعة الجديدة من المحرك (جديد، شغالة):** عند صاحب المحرك الفريمات من 15.7 إلى 17.4-18.4، والهبوطات 12.7-15.7 بدل 8.8-10.
- **مفاتيح جديدة (مطفية، في متقدم > الإصلاحات):**
  - *ربط ذاكرة العالم دفعة وحدة:* أسوأ فريم وقت التحميل 170-210 ملي ثانية بدل 300-555.
  - *تتبع أشعة حقيقي بالكرت* (تجريبي: أبطأ وممكن يرمش).
  - *إبقاء كتابات الشيدر على الكرت* (زي GPU_RESIDENT حق Whiplash؛ تقريبًا +1 فريم بس ممكن يخرب الوجوه والشعر).
  - من Whiplash: *إعادة بناء الجداول بعد القطع* و*قراءة دقيقة للتكسترات المشتركة* (لتكسترات غلط أو إضاءة قديمة)، و*الذاكرة الاحتياطية حسب المساحة*.
  - *تنظيف قيم الألوان الخربانة* يبقى شغال.
- **المشغّل:** يستخدم سكربت التشغيل الجديد للمحرك، وMFG Unlocker لسا يجي مع Sunline وما ينزّل شي من النت.

**الأداء على RTX 4070 Ti (p13):** القوائم 120 فريم، وفي أثقل الأماكن حوالي 15 إلى 22 فريم. الحد هو المعالج مو كرت الشاشة. أرقام p14 تنضاف بعد التجربة.
