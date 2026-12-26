# Sunline

A simple Windows launcher for running your own Xbox Series copy of the game on PC, on **Sunline Engine 4.0**
(built from Vodka, with our patch).
**Download → choose your game folder → PLAY.**

> ⚠️ Experimental. No game files are included: you need your own legally obtained copy of the game
> (Xbox Series 1.0.2.1). Sunline downloads nothing by itself; the only exception is the optional Arabic
> translation, taken from that project's own releases.

## How to play
1. Download `Sunline-v3.0-bN.zip` from **[Releases](../../releases/latest)** and extract it anywhere (an SSD is best).
2. Open `Sunline.exe`: the first-time setup asks for your game folder and graphics card (found by itself).
3. On **Graphics**, pick a preset. Press **Play**.

**Updating:** press **Check for updates** in Sunline. Settings and saves stay.

The engine comes built in the zip. Its first start prepares its shaders before the game window
appears (a progress bar and a turning tyre show it is working); later starts are quick. If Windows SmartScreen
warns about the app, click **More info → Run anyway** (it isn't signed).

## The engines
| Engine | Based on | In-game menu | Notes |
|---|---|---|---|
| Sunline Engine 4.0 (NVIDIA, and AMD Radeon: experimental) | Vodka Continued 1.1.0-beta.2 + `patches/vodka2-ours.patch` (v3a), with AMD's FSR | F10 | the most frames so far |

Darner and CNF are out of Sunline for now: their sources are offline. Their setup scripts and patches are kept in
`old-engines\`, to bring them back if they return.

Each engine keeps its saves and shader cache in its own folder under `%LOCALAPPDATA%` (`vodka`, `larp`,
`darner`). The first start of a new engine copies the saves of another one, so you continue where you were.
Inside the engines' own menus they are named Sunline; their licences and credits are below.

## Graphics and performance
- **Presets** at the top of the page set every option of every engine's menu at once: the one recommended for
  your PC (by its card memory and RAM), **Series S**, **Series X**, **Performance** and **High quality**.
  Frame generation is on in all of them. The **Ray tracing / RTX** switch beside them is turned off by Series S
  and on by the others; you can change it yourself.
- **Quick** shows the main options (resolution, upscaler and its mode, frame generation); **All settings**
  shows every section of the engine's menu, one under the other.
- Saved profiles of your own are in **Settings → Graphics**.

**VSync** (a switch on the same page): in Sunline Engine 4.0 the screen's refresh paces the frames; in Darner each frame waits
for the refresh (no tearing); CNF has none.

## Fixes
**Settings → Fixes** lists each of our fixes with an on/off switch, marked when an engine does not support it:
RAM drain, shaders before the game, the Arabic game executable recognised, and the engine fixes.

## Arabic translation
The **Arabic translation** page installs Kindiboy's full Arabic translation (enmaworld.com): the installer is taken
from the project's own releases and checked against its published checksum; the translated videos (1.2 GB) are
optional. Menus all in Arabic, or in English with dialogue and phone in Arabic. With the translation in, an engine
with no game settings saved yet starts with Arabic chosen, dialogue subtitles on and speaker names shown (a switch
on the same page). The engine runs the translated game.

A dialect in its place, if you like (adults only): **Saudi**, by DVR Launcher, or **Egyptian**, by ERROR404. Sunline downloads it
from its author's own release, checks it, and puts it in with the game at Play; the game folder is not changed.

## Online
The **Cheats** page (under Mods) puts Kerosene into the game (its menu: F4) and turns on, at each start, the cheats
picked there: never dies, infinite fuel and ammo, no police, money that never goes down. They work online too.

Hosting also gives a **Steam code**: friends type it in Join and play through Steam's relays, with no port to open
(Steam open and signed in for everyone).

The Online page's **Public servers** tab lists the servers open now on VI:MP's public list and joins one in a click,
with no port to open.

The **Online** page plays with friends (Sunline online, built from the source of VI:MP, the GTA VI multiplayer). One of you
hosts: Sunline starts the server hidden on that PC while it is open, asks the router to open port 7788 (UPnP) and
shows the address to send. The others type that address and press **Join and play**. The game plays through Vodka
2.0 in free roam, on a copy of the saves (the story saves do not change). A password is optional. When the router
does not open the port by itself (UPnP off, or an internet provider that shares one address between homes), Sunline
says so: then a friend hosts, or friends on the same Wi-Fi join at the PC's home address. The first time, Windows
asks whether sunline-server may use the network: choose Allow.

## Diagnostics
The **Diagnostics** page shows whether the game folder, its executable, the card and the engine are ready, the last
start (engine, when it ended, how long you played, how it ended), each engine's last session side by side, and the
logs. Shaders can be deleted per engine from **Home** or **Settings → Files**.

## Requirements
- Windows 10 (19045) or Windows 11, 64-bit, a CPU with AVX2
- NVIDIA GeForce RTX recommended (DLSS); frame generation on RTX 40/50, or on RTX 20/30 through MFG Unlocker
- 32 GB RAM, a Windows paging file of 16-48 GB on an SSD
- NVIDIA Control Panel → Manage 3D Settings → **Shader Cache Size → Unlimited**

## What's in the folder
| Path | What it is |
|---|---|
| `mods\` | the mods for the Mods page (Protagonist Swap comes with Sunline; mods you add go here too) |
| `online\` | the Online page: its server and client (built from VI:MP's source), the server's resources and licences |
| `Sunline.exe` | the launcher |
| `Vodka2\target\release\vodka.exe` | Sunline Engine 4.0: Vodka with our patch, its replacement shaders, Microsoft's D3D12 runtime, NVIDIA's Streamline / DLSS, AMD's FSR and SDL3 (PlayStation pads) |
| `CNF\target\release\larp.exe` | CNF with our patch, the D3D12 runtime and NVIDIA's files |
| `Darner\target\release\darner.exe` | Darner with our patch |
| `Darner\target\release\D3D12\` | Microsoft's D3D12 runtime 1.614 (signed by Microsoft) and its licence |
| `Darner\nvidia-sdk\` | NVIDIA Streamline, DLSS, DLSS Frame Generation and Reflex, with their licences |
| `patches\`, `setup\` | our patches and the scripts that build each engine from source |
| `logs\`, `launcher.json` | logs and your settings (made at the first start) |

Sunline never writes into the game folder (the Arabic translation's installer does, and keeps the originals).

## Building from source
- Launcher: install Rust, then `source\build.bat`.
- Engines (Git, Rust and the Visual Studio C++ build tools): `setup\setup-vodka2.bat <source zip>` unpacks the source of
  Vodka Continued 1.1.0-beta.2 (checked by its SHA-256), applies our patch and builds it.

## License and credits
GPL-3.0-or-later. Vodka by skuza-oss and its contributors, Vodka Continued by ClemEsBot1 and its contributors, CNF (larp) by gamingwithhomie and its contributors,
Darner (formerly VIctory-NVIDIA) by its authors, VIctory-Hydra by ToLIManl (engine quality patches), Whiplash,
foxhound, VIctory and its forks by their authors; each engine's licence is in its folder. The Arabic translation is
Kindiboy's (enmaworld.com). Microsoft's D3D12 runtime, NVIDIA's Streamline / DLSS files, AMD's FSR and SDL3 are bundled unchanged with
their licences and remain theirs (`THIRD-PARTY-NOTICES.txt`). NVIDIA, DLSS and Reflex are trademarks of NVIDIA
Corporation; Sunline is not made or endorsed by NVIDIA, Microsoft or the game's publisher.

---

## بالعربي

**Sunline** مشغّل بسيط لتشغيل نسختك من اللعبة (Xbox Series) على الكمبيوتر، ومحركه **Sunline Engine 4.0**.
أُزيل محركا Darner وCNF مؤقتًا لأن مصدرهما لم يعد متاحًا، وحُفظت ملفاتهما في `old-engines\` لإعادتهما إن عادا.

**طريقة اللعب:**
1. حمّل `Sunline-v3.0-bN.zip` من صفحة **[Releases](../../releases/latest)** وفك الضغط في أي مكان (يفضّل على SSD).
2. افتح `Sunline.exe`: إعداد أول تشغيل يطلب مجلد اللعبة وكرت الشاشة (يتعرّف عليه لحاله).
3. من **الرسوم والأداء** اختر إعدادًا جاهزًا، واضغط **تشغيل**.

**التحديث:** اضغط **التحديثات** داخل Sunline، وتبقى إعداداتك وحفظك كما هي.

المحرك يجي مبني داخل الملف. أول تشغيل يجهّز الشيدرز قبل ما تظهر نافذة اللعبة (فيه شريط تقدّم وكفر
يلف يوضّح إن البرنامج شغّال)، والتشغيلات بعدها سريعة.

**المحرك:** Sunline Engine 4.0 (مبني على Vodka)، الأعلى في الإطارات، ويعمل على NVIDIA وAMD.
كل محرك يحفظ ملفات الحفظ والشيدرز في مجلده داخل `%LOCALAPPDATA%`، وأول تشغيل لمحرك جديد ينسخ حفظ المحرك الثاني.

**الرسوم والأداء:** الإعدادات الجاهزة فوق الصفحة تضبط كل خيارات قوائم المحركات دفعة وحدة: الموصى به لجهازك،
وSeries S، وSeries X، وأداء، وجودة عالية، وتوليد الإطارات شغّال فيها كلها. زر **تتبع الأشعة** يطفيه Series S
وتشغّله البقية. «سريعة» فيها الخيارات الأساسية، و«كل الإعدادات» فيها كل أقسام قائمة المحرك.

**الإصلاحات:** في **الإعدادات ← الإصلاحات** كل إصلاح له مفتاح تشغيل وإيقاف، والمحرك اللي ما يدعمه مكتوب.

**التعريب:** صفحة **التعريب** تثبّت تعريب Kindiboy الكامل (enmaworld.com) من مصدر المشروع نفسه بعد التحقق منه،
والفيديوهات المترجمة اختيارية. ومع التعريب، المحرك اللي ما عنده إعدادات محفوظة يبدأ بالعربي مع ترجمة الحوارات
واسم المتحدث.

**اللهجات (اختيارية، للكبار فقط):** بدل الفصحى تقدر تختار **السعودية** (من DVR Launcher) أو **المصرية** (من ERROR404)، وتنزل من صفحة صاحبها وتدخل كمود بدون تغيير ملفات اللعبة.

**الغش:** صفحة تحت المودات تضع Kerosene في اللعبة (قائمته: F4)، وتشغّل عند كل بداية ما تختاره: لا يموت، بنزين وذخيرة لا تنتهي، لا شرطة، وفلوس لا تنقص. ويعمل في الأونلاين أيضًا.

**عبر Steam:** تعطيك الاستضافة أيضًا كود Steam، يكتبه أصدقاؤك في الانضمام ويلعبون عبر خوادم Steam الوسيطة بلا منفذ تفتحه (يلزم أن يكون Steam مفتوحًا ومسجّل الدخول عند الجميع).

**سيرفرات عامة:** تبويب في صفحة أونلاين يعرض السيرفرات المفتوحة الآن في قائمة VI:MP العامة، وتدخل أحدها بضغطة، بلا منفذ تفتحه.

**أونلاين:** صفحة **أونلاين** تلعب فيها مع ربعك (أونلاين Sunline، مبني من مصدر VI:MP لمود اللعب الجماعي). واحد يستضيف:
Sunline يشغّل السيرفر مخفي على جهازه طول ما هو مفتوح، ويطلب من الراوتر يفتح المنفذ 7788 (UPnP)، ويعرض العنوان اللي
ترسله لربعك. والباقي يكتبون العنوان ويضغطون **ادخل والعب**. اللعب يكون بوضع التجول الحر، وعلى نسخة
من ملفات الحفظ (حفظ القصة ما يتغير). كلمة السر اختيارية. لو الراوتر ما فتح المنفذ (UPnP مطفي، أو مزود الإنترنت
يعطي عنوان مشترك)، Sunline يقول لك: وقتها واحد من ربعك يستضيف، أو اللي على نفس الواي فاي يدخلون على عنوان جهازك
في البيت. أول مرة، ويندوز يسألك إذا sunline-server يقدر يستخدم الشبكة: اختر السماح.

**التشخيص:** يعرض جاهزية مجلد اللعبة وملف التشغيل والكرت والمحرك، وآخر تشغيل ومدة اللعب ونتيجته، وآخر جلسة لكل
محرك، والسجلات.

**مهم:** لوحة تحكم NVIDIA ← **Shader Cache Size** على **Unlimited**، و32 جيجا رام، وملف ترحيل 16 إلى 48 جيجا على SSD.

> ⚠️ البرنامج تجريبي. ما فيه أي ملفات من اللعبة، ولازم تكون عندك نسختك الخاصة. Sunline ما ينزّل أي شي، إلا
> التعريب الاختياري من مصدره.
