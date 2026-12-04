# Sunline v2.1.1 (engine Darner e3dc83a, patch p15)

**Download `Sunline-v2.1.1.zip`, extract it anywhere (an SSD is best), open `Sunline.exe`, choose your game folder, pick a preset, press PLAY.** Microsoft's D3D12 runtime, NVIDIA's DLSS / frame generation files and MFG Unlocker are in the zip (see `THIRD-PARTY-NOTICES.txt`).

### New in this update (patch p15)
- **Engine moved to Darner** (VIctory-NVIDIA's new name, 2026-12-04): 629 changes since our last engine, among them faster shader translation (+13 % in its author's runs), texture uploads with a time limit a frame (+19 % walking, RTX 4090), the title's job threads at normal priority (heavy scenes 44.7 → 40.8 ms a frame), 1.5-2.4 GB less card memory for small textures, smoother DLSS frame generation, Reflex, the pipeline library no longer rebuilt for 80 minutes after an update, and smeared reflections fixed.
- **Sunline starts `darner.exe play` directly**, with all of Darner's tested settings (the old launch script was missing more than 40 of them).
- **Every shader built before the first start** of each build (10-30 minutes, once, with a progress bar). Measured here: stops longer than a quarter second went from 24 to 5 in a session, the longest from 3.8 s to 0.35 s, waits for a new shader from 16 to 1.
- **Engine quality settings (new, from VIctory-Hydra):** detail distance, shadow resolution, light shafts and fog, small far objects, car detail, trees, grass, glass and particle shadows: the game's own settings, changed in its code before it starts and checked byte for byte against the game's file (all 24 places match Xbox Series 1.0.2.1). In **Game Settings → Engine quality**, and in the presets.
- **New presets:** *Weak cards*, *Max performance*, *Balanced*, *Quality*, and *Ultra*, which goes above the console (detail 1.00, shadows 2048, ultra trees, lit water).
- **New switches:** smoother frame generation (on), startup crash guard (on), skip instead of freezing for a new shader, and three of Darner's submit-thread switches to test (split sending, asking the write watch ahead, asking without resetting).
- **Performance lab (new):** plays the game by itself from the same save and route for each engine variant and shows which is fastest on your PC (source builds).
- Kept from p14: steady card memory budget, intro movies skipped, the DLSS black-screen fix, gray stand-in switch, Whiplash's two switches.

### Measured on an RTX 4070 Ti / Ryzen 7 7700X / 32 GB, Windows 10
Menus 120 fps. In the world about 19-27 fps rendered, depending on the place (frame generation doubles what is shown). The limit is the CPU thread that prepares each frame (40-48 ms a frame), not the graphics card (about 70 % busy).

Experimental. No game files are included: you need your own copy of the game.

---

**حمّل `Sunline-v2.1.1.zip`، فكّه في أي مكان (الأفضل على SSD)، افتح `Sunline.exe`، اختر مجلد اللعبة وإعداد جاهز، واضغط تشغيل.**

### الجديد في هالتحديث (إصلاحات p15)
- **المحرك صار Darner** (الاسم الجديد لـ VIctory-NVIDIA، 4 ديسمبر): 629 تعديل، منها ترجمة شيدرات أسرع (+13%)، ورفع تكسترات بحد وقت لكل فريم (+19% وقت المشي)، وأولوية خيوط اللعبة (المشاهد الثقيلة من 44.7 إلى 40.8 ملي ثانية)، وذاكرة كرت أقل بـ1.5 إلى 2.4 جيجا، وتوليد إطارات أنعم، وReflex، وإصلاح الانعكاسات المسيّحة.
- **Sunline يشغّل `darner.exe play` مباشرة** بكل إعدادات Darner المجرّبة (السكربت القديم كان ناقصه أكثر من 40 إعداد).
- **بناء كل الشيدرات قبل أول تشغيل** بعد كل تحديث (10 إلى 30 دقيقة، مرة وحدة). عندنا: التوقفات الطويلة نزلت من 24 إلى 5 في الجلسة، وأطولها من 3.8 ثانية إلى 0.35.
- **إعدادات جودة المحرك (جديد، من VIctory-Hydra):** مسافة التفاصيل، ودقة الظلال، وأشعة الضوء والضباب، والأشياء الصغيرة البعيدة، وتفاصيل السيارات، والأشجار، وظلال العشب والزجاج. تتغيّر في كود اللعبة قبل ما تبدأ، وكل مكان يتحقق منه على ملف اللعبة.
- **إعدادات جاهزة جديدة:** كروت ضعيفة، أقصى أداء، متوازن، الجودة، وألترا أعلى من إعدادات الإكس بوكس.
- **مفاتيح جديدة:** توليد إطارات أنعم (شغّال)، حماية من كراش البداية (شغّالة)، تخطّي بدل التجميد عند شيدر جديد، وثلاث مفاتيح تجربة لخيط الإرسال.
- **مختبر الأداء (جديد):** يشغّل اللعبة لحاله ويقارن نسخ إعدادات المحرك على جهازك.

**الأداء على RTX 4070 Ti:** القوائم 120 فريم، وفي العالم حوالي 19 إلى 27 فريم حسب المكان. الحد هو المعالج مو كرت الشاشة.
