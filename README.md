# Sunline

A simple Windows launcher for **VIctory** (Xbox Series compatibility layer), built around
**[VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)** (on the
[foxhound](https://github.com/readmet3xt-lab/foxhound) line): **DLSS**, a 2560x1440 picture and DLSS frame generation.
**Download → choose your game folder → PLAY.**

> ⚠️ Experimental. Measured on one PC (Windows 10, Ryzen 7 7700X, RTX 4070 Ti, 32 GB) with commit `63b902f`: about
> **16-19 fps** rendered in the world (the card ~96% busy; the picture is complete, faces and eyes included),
> DLSS Quality at 2560x1440, no crash in the measured runs. Frame generation 2x shows about twice as many (30-38).
> No game files are included. You need your own legally obtained copy of the game.

## How to play
1. Download `Sunline-v2.1.1.zip` from **[Releases](../../releases/latest)** and extract it anywhere (an SSD is best).
2. Open `Sunline.exe`, choose your language, your game folder and your graphics card.
3. Press **▶ PLAY**.

Everything is in the zip: Microsoft's D3D12 runtime and NVIDIA's DLSS and frame generation files are bundled
(see `THIRD-PARTY-NOTICES.txt`), so nothing is downloaded. The first PLAY builds the shaders (a few minutes).
If Windows SmartScreen warns about the app, click **More info → Run anyway** (it isn't signed).

**Important:** NVIDIA Control Panel → Manage 3D Settings → **Shader Cache Size → Unlimited**. A part of the shaders
is kept only in the driver's own cache; with a small cache they are built again at every start.

In the game: **F1** settings menu, **F3** stats panel. The window title shows the shaders still being built.

## Requirements
- Windows 10 (19045) or Windows 11, 64-bit, a CPU with AVX2
- NVIDIA GeForce RTX (DLSS); frame generation needs an RTX 40/50 and hardware-accelerated GPU scheduling.
  Other cards run with the game's own upscaler (Series S profile), not tested here.
- 32 GB RAM, a Windows paging file of 16-48 GB on an SSD

## Settings
Sunline opens to Home, with Game Settings (F1), Menu Music and Advanced in the sidebar.

- **Game Settings (F1):** every option of the in-game F1 menu (32), in four sections: graphics, display and
  controls, lighting, and engine switches. Hover an option for a short description. Set them before you play: no
  need to start the game and restart it. What you change in F1 during the game shows here at the next start.
- **Advanced → Patches:** each of our patches with an on/off switch and a description (list below). The risky ones
  are off and marked ⚠. **Back to the recommended patches** restores the measured set.

The recommended NVIDIA profile is Series X 1440p, DLSS Quality, and 2× frame generation on supported RTX cards.

Choose a local MP3 or WAV in Menu Music. The controls next to Play change the level or stop the track.
The default is 10% and the range is 0–25%. Music pauses while the game runs. Sunline saves your music
preferences with the other launcher settings. The language switch is at the far right of the header.
Reset All Settings asks for confirmation before restoring defaults, including saved game paths.

## What Sunline adds to VIctory-NVIDIA
Switches in **Advanced → Patches** (on by default unless marked):

| Patch | What it does |
|---|---|
| Build shaders before the game starts | the shaders earlier runs drew with are built first (`victory ready`, a progress bar); the pipeline library is filled once (68 s → 6 s here) |
| Game buffers in card memory (2 GB) | copying data back went from 22 to 13 ms a frame |
| 14 shader build workers | a new cache fills faster |
| Turn off the new memory manager | on (SLOT_EVICT, ALLOCATOR_TRIM, BUDGET_PACK), new memory was waited for 51,000 times in a session and the game ran at 12 fps here |
| Fix dark squares on the sea | leaves out the water's two tiled volumetrics (`VICTORY_SKIP_PIPELINES`), which left dark squares behind boats on NVIDIA |
| ⚠ Don't wait for new memory (off) | experimental: may reduce scene-entry stutter; VIctory-NVIDIA's notes report one device-lost crash |
| ⚠ Wait for every shader before drawing (off) | the long waits trip the game's watchdog with this engine: Not Responding, then a crash |

Built into our VIctory-NVIDIA build (`patches/nv-ours.patch`), always on:
- **The shaders still being built in the window title**, while you play.
- DLSS keeps working when the driver gives no DLSS mode for the render size (DLAA takes it) instead of a black screen.
- The shader skip list works in a release build (it was diagnostics-only).
- The launch script keeps going when VIctory writes its normal messages (a caller that stopped at stderr ended it).

Sunline also shows a progress bar with the time left while VIctory-NVIDIA is built or updated, and notices an
outdated build and offers **Update**.

## What's in the folder
| Path | What it is |
|---|---|
| `Sunline.exe` | the launcher |
| `VIctory-NVIDIA\target\release\victory.exe` | VIctory-NVIDIA commit `63b902f` + `patches/nv-ours.patch` |
| `VIctory-NVIDIA\target\release\D3D12\` | Microsoft's D3D12 runtime 1.614 (signed by Microsoft) and its licence |
| `VIctory-NVIDIA\nvidia-sdk\` | NVIDIA Streamline, DLSS, DLSS Frame Generation and Reflex, with their licences |
| `VIctory-NVIDIA\scripts\` | its launch script and download scripts |
| `logs\`, `launcher.json` | logs and your settings (made at the first start) |

Sunline never writes into the game folder.

## Building from source

The Windows GitHub Actions workflow tests the launcher, builds the pinned VIctory-NVIDIA revision
with the patch in this repository, and produces a preview ZIP and SHA-256 checksum. Find the files
in the completed run's `Sunline-Windows-preview` artifact.

- Launcher: install Rust, then `source\build.bat`.
- VIctory-NVIDIA: `setup\setup-nv.bat` (Git, Rust and the Visual Studio C++ build tools): it clones
  `trustno1-coder/VIctory-NVIDIA` at `63b902fe1720a5188ee79d94a88c8de0470f6349`, applies the patch and builds.

## License and credits
GPL-3.0-or-later, as VIctory. VIctory-NVIDIA by trustno1-coder, foxhound by readmet3xt-lab, VIctory and its forks
by their authors. Microsoft's D3D12 runtime and NVIDIA's Streamline / DLSS files are bundled unchanged with their
licences and remain theirs (`THIRD-PARTY-NOTICES.txt`). NVIDIA, DLSS and Reflex are trademarks of NVIDIA
Corporation; Sunline is not made or endorsed by NVIDIA or Microsoft.

---

## بالعربي

**Sunline** مشغّل بسيط لـ VIctory، مبني على **VIctory-NVIDIA**: فيه **DLSS** وصورة بدقة 1440p وتوليد الإطارات.

**طريقة اللعب:**
1. حمّل `Sunline-v2.1.1.zip` من صفحة **[Releases](../../releases/latest)** وفك الضغط في أي مكان (يفضّل على SSD).
2. افتح `Sunline.exe`، واختر اللغة ومجلد اللعبة وكرت الشاشة.
3. اضغط **▶ تشغيل**.

كل الملفات داخل الملف المضغوط (مكتبة D3D12 من مايكروسوفت وملفات DLSS من NVIDIA)، فما يحتاج يحمّل شي.
أول تشغيل بس يبني الشيدرات، ويصير مرة وحدة.

**مهم:** افتح لوحة تحكم NVIDIA، وخل **Shader Cache Size** على **Unlimited**. بدونه تنبني الشيدرات من جديد كل مرة.

داخل اللعبة: **F1** للإعدادات و**F3** للإحصائيات.

**الإعدادات:**
- **إعدادات اللعبة (F1):** كل خيارات قائمة F1 (32 خيار) في أربع أقسام: الرسوم، والعرض والتحكم، والإضاءة،
  ومفاتيح المحرك. وقّف بالماوس على أي خيار يطلع لك وصفه. تضبطها قبل اللعب بدون ما تشغّل اللعبة وتقفلها.
- **إعدادات متقدمة ← الإصلاحات:** كل ترقيعاتنا مع زر تشغيل وإيقاف ووصف بسيط. الخطيرة مطفّية ومعلّمة ⚠،
  وزر «رجّع الترقيعات الموصى بها» يرجّع الإعداد اللي قسناه.

> ⚠️ البرنامج تجريبي. على كرت 4070 Ti الفريمات حوالي 16 إلى 19، والرسوم كاملة بتفاصيل الوجه والعيون. توليد الإطارات يضاعفها في العرض (30 إلى 38).
> ما فيه أي ملفات من اللعبة، ولازم تكون عندك نسختك الخاصة.

تقدر تختار ملف MP3 أو WAV من صفحة «موسيقى المنيو». التحكم بالصوت والإيقاف جنب زر التشغيل،
والصوت يبدأ على 10% وحدّه الأعلى 25%. يحفظ Sunline تفضيلاتك تلقائيًا.
زر اللغة بأقصى اليمين، وإعادة ضبط الإعدادات تسترجع الإعدادات الافتراضية بعد التأكيد.
