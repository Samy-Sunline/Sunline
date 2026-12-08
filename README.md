# Sunline

A simple Windows launcher for **Darner** (formerly VIctory-NVIDIA), an Xbox Series compatibility layer:
**DLSS**, a 2560x1440 picture, DLSS frame generation, and the game's own graphics settings tuned per preset.
**Download → choose your game folder → PLAY.**

> ⚠️ Experimental. Now on **Darner** (`aed329f`, 2026-12-07) with our patch **p16e**. Measured on one PC (Windows 10,
> Ryzen 7 7700X, RTX 4070 Ti, 32 GB): menus 120 fps, about **19-27 fps** rendered in the world (the limit is the CPU
> preparing each frame, not the card); frame generation 2x doubles what is shown. With every shader built ahead,
> stops longer than a quarter second went from 24 to 5 in a session (the longest from 3.8 s to 0.35 s).
> No game files are included. You need your own legally obtained copy of the game.

## How to play
1. Download `Sunline-v2.1.1.zip` from **[Releases](../../releases/latest)** and extract it anywhere (an SSD is best).
2. Open `Sunline.exe`, choose your language, your game folder and your graphics card.
3. Pick a preset (**Presets ▾**) and press **▶ PLAY**.

The first PLAY after an update builds **every shader of the game** before it starts (10-30 minutes, once); after
that the game no longer stops to build them while you play. If Windows SmartScreen warns about the app, click
**More info → Run anyway** (it isn't signed).

**Important:**
- NVIDIA Control Panel → Manage 3D Settings → **Shader Cache Size → Unlimited**. The built shaders live in the
  driver's own cache; with a small cache they are thrown away and built again.
- Close other programs before playing: the game and the layer use 20+ GB of RAM.
- Resizable BAR on, and Windows 11 24H2 if you can: Darner's graphics-heap twin (+15 % in its own runs) needs
  GPU upload heaps, which Windows 10 does not have.

In the game: **F1** settings menu, **F3** stats panel.

## Requirements
- Windows 10 (19045) or Windows 11, 64-bit, a CPU with AVX2
- NVIDIA GeForce RTX (DLSS); frame generation needs an RTX 40/50 and hardware-accelerated GPU scheduling.
- 32 GB RAM, a Windows paging file of 16-48 GB on an SSD

## Presets
**Presets ▾** in the top bar sets the picture, the light estimate and the game's own engine settings at once:

| Preset | Picture | Engine settings |
|---|---|---|
| Weak cards | Series S 960x540, DLSS Performance, 60 fps | detail 0.25, shadows 1024, low fog, small far objects hidden (3.0), simpler cars, no grass/glass shadows |
| Max performance | Series S 960x540, DLSS Performance | detail 0.35, shadows 1280, low fog, small far objects hidden (2.0), simpler cars |
| Balanced | Series S 1280x720, DLSS Quality | the game's detail, shadows 1536 |
| Quality | Series X 2560x1440, DLSS Balanced | the game's own |
| Ultra | Series X 2560x1440, DLSS Quality, lit water | **above the console:** detail 1.00, shadows 2048, ultra trees |

Every engine setting is also in **Game Settings → Engine quality**, one by one. They are changed in the game's
code before it starts; each place is checked byte for byte against the game's file (Xbox Series 1.0.2.1) and left
alone if it differs. Reflex is on and DLSS picks its model per mode (Darner's tested choice).

## Settings
- **Game Settings (F1):** the in-game F1 menu's options, set before you play, plus **Engine quality**.
- **Advanced → Patches:** each of our patches with an on/off switch and a description. The risky ones are off and
  marked ⚠.
- **Setup → Performance lab:** plays the game by itself from the same save and route once per engine variant and
  shows which is fastest on your PC (needs a source build of Darner; see below).

## What Sunline adds to Darner
Switches in **Advanced → Patches** (on by default unless marked):

| Patch | What it does |
|---|---|
| Skip the intro movies | a 4K intro movie stayed open and the game waited on its loading screen |
| Steady card memory budget | the lowest budget Windows gives is kept (it moved 2,924 times in a 16-minute session): fewer hitches |
| Smoother frame generation | the sending thread presents: late frames 31-43 % → 15-28 %, no flicker (Darner's numbers) |
| Startup crash guard | holds one first-frame call until the game's ring buffer exists (from VIctory-Hydra) |
| Skip, don't freeze, for a new shader (off) | draws wait at most a few frames for a shader not built yet instead of up to 10 s |
| Gray stand-in for late textures (off) | for 8 GB cards; on an RTX 4070 Ti it drew smoke as gray triangles |
| ⚠ Split sending to the card (off) | submit prep 43 → 27 ms in one player's run; distant trees may flicker |
| ⚠ Ask Windows about written memory ahead / without resetting (off) | moves the 7-8 ms a frame the submitting thread spends on the write watch; not measured yet: use the lab |
| ⚠ Lock-free texture checks (off) | +0.3 to +0.9 fps on one PC; textures may go wrong |
| ⚠ Real ray tracing on the card (off) | DXR on the RT cores instead of the light estimate; much slower |
| Remake tables after cut lists / Exact shared-texture reads (off) | from Whiplash: for wrong textures or stale lighting |

Built into our Darner build (`patches/darner-ours.patch`):
- **Engine quality settings** (VIctory-Hydra's engine patches): detail distance, shadow resolution, light shafts and
  fog, small far objects, car detail, trees, grass, glass and particle shadows. Off unless a preset or you set them.
- DLSS keeps working when the driver gives no DLSS mode for the render size (DLAA takes it) instead of a black screen.
- The steady card memory budget, the gray stand-in switch and the two Whiplash switches above.

Sunline starts `darner.exe play` itself (with Darner's full tested settings), builds every shader before the first
start of each build with a progress bar, and notices an outdated build and offers **Update**.

## What's in the folder
| Path | What it is |
|---|---|
| `Sunline.exe` | the launcher |
| `Darner\target\release\darner.exe` | Darner `aed329f` + `patches/darner-ours.patch` (p16e) |
| `Darner\target\release\D3D12\` | Microsoft's D3D12 runtime 1.614 (signed by Microsoft) and its licence |
| `Darner\nvidia-sdk\` | NVIDIA Streamline, DLSS, DLSS Frame Generation and Reflex, with their licences |
| `Darner\scripts\` | its scripts (D3D12 and DLSS downloads, the benchmark) |
| `logs\`, `launcher.json` | logs and your settings (made at the first start) |

Sunline never writes into the game folder. Darner keeps its shader cache, settings and saves in
`%LOCALAPPDATA%\darner`.

## Building from source
- Launcher: install Rust, then `source\build.bat`.
- Darner: `setup\setup-nv.bat` (Git, Rust and the Visual Studio C++ build tools): it clones Darner at
  `aed329fad64cbb6f27219affd465728a5af74adf`, applies the patch and builds (about 5-30 minutes).
- The performance lab (`setup\lab.bat`) builds Darner's measuring build once and runs `scripts\bench.ps1` for each
  variant; results in `logs\lab-results.md`.

## License and credits
GPL-3.0-or-later, as VIctory. Darner (formerly VIctory-NVIDIA) by trustno1-coder and its contributors, VIctory-Hydra
by ToLIManl (engine quality patches), Whiplash, foxhound, VIctory and its forks by their authors. Microsoft's D3D12
runtime and NVIDIA's Streamline / DLSS files are bundled unchanged with their licences and remain theirs
(`THIRD-PARTY-NOTICES.txt`). NVIDIA, DLSS and Reflex are trademarks of NVIDIA Corporation; Sunline is not made or
endorsed by NVIDIA or Microsoft.

---

## بالعربي

**Sunline** مشغّل بسيط لـ **Darner** (اسمه القديم VIctory-NVIDIA): فيه **DLSS** وصورة بدقة 1440p وتوليد الإطارات،
وإعدادات رسوم اللعبة نفسها مضبوطة في كل إعداد جاهز.

**طريقة اللعب:**
1. حمّل `Sunline-v2.1.1.zip` من صفحة **[Releases](../../releases/latest)** وفك الضغط في أي مكان (يفضّل على SSD).
2. افتح `Sunline.exe`، واختر اللغة ومجلد اللعبة وكرت الشاشة.
3. اختر إعداد جاهز (**إعدادات جاهزة ▾**) واضغط **▶ تشغيل**.

أول تشغيل بعد أي تحديث يبني **كل شيدرات اللعبة** قبل ما تبدأ (من 10 إلى 30 دقيقة، مرة وحدة)، وبعدها اللعبة ما توقف
تبني شيدرات وأنت تلعب.

**مهم:**
- لوحة تحكم NVIDIA ← **Shader Cache Size** على **Unlimited**، وإلا الشيدرات تنمسح وتنبني من جديد.
- سكّر البرامج الثانية قبل اللعب: اللعبة تاخذ أكثر من 20 جيجا رام.
- Resizable BAR شغّال، وWindows 11 24H2 لو تقدر (ميزة heap twin في Darner تحتاجه).

**الإعدادات الجاهزة:** كروت ضعيفة، أقصى أداء، متوازن، الجودة، وألترا (أعلى من إعدادات الإكس بوكس: مسافة التفاصيل
1.00 وظلال 2048 وأشجار ألترا). كل إعدادات المحرك موجودة كمان وحدة وحدة في **إعدادات اللعبة ← جودة المحرك**، وكل
تعديل يتحقق منه على ملف اللعبة قبل ما يتطبق.

**مختبر الأداء (صفحة الإعداد):** يشغّل اللعبة لحاله من نفس الحفظ ونفس المسار مرة لكل نسخة من إعدادات المحرك،
ويوريك أيها الأسرع على جهازك.

> ⚠️ البرنامج تجريبي. على RTX 4070 Ti: القوائم 120 فريم، وفي العالم حوالي 19 إلى 27 فريم، وتوليد الإطارات يضاعفها
> في العرض. ومع بناء الشيدرات مسبقًا، التوقفات الطويلة نزلت من 24 إلى 5 في الجلسة. ما فيه أي ملفات من اللعبة،
> ولازم تكون عندك نسختك الخاصة.
