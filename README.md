<div align="center">

<img src="docs/images/icon.png" width="96" alt="">

# Sunline

**A Windows launcher that plays your own Xbox Series copy of the game on PC**<br>
in Arabic and English, on **Sunline Engine 5.0**

**[Download](../../releases/latest)** · **[What's new](RELEASE-NOTES.md)** · **[What changed in the engine](WHAT-CHANGED.md)** · **[بالعربية](#بالعربية)**

<img src="docs/images/home-en.png" width="820" alt="Sunline's home page">

</div>

<br>

> ⚠️ **Experimental.** No game files are included. You need your own legally obtained copy (Xbox Series 1.0.2.1).

## Start playing

1. Download `Sunline-v3.0-bN.zip` from **[Releases](../../releases/latest)** and extract it anywhere. An SSD is best.
2. Open `Sunline.exe` and choose your game folder. Your graphics card is found by itself.
3. Pick a preset on **Graphics** and press **Play**.

- **The first start** prepares the shaders before the game window appears, with a progress bar. Later starts are quick.
- **To update,** press **Check for updates** in Sunline. Your settings and saves stay.
- **If Windows SmartScreen warns you,** click **More info → Run anyway**. The app is not signed.

## What it does

| | What you get |
|---|---|
| **Graphics** | Presets for Performance, Series S, Series X and High, and your own choices. DLSS, FSR, frame generation, ray tracing and DLSS 5, and every engine setting with a search |
| **In the game** | The settings menu and the performance panel, in Arabic or English |
| **Arabic** | The full Arabic translation. Saudi or Egyptian dialect if you like (adults only) |
| **Online** | Host, join a friend, or enter a public server. A Steam code needs no open port |
| **Mods** | Play as another character, a speedometer, a wider or narrower camera, and mods of your own |
| **Cheats** | Ready sets and single switches, in the story and online |
| **Saves** | Play on with your saves from another launcher on your PC, and go back to an earlier time |
| **Care** | Checks the game's files and repairs them from your own copy |

<div align="center">
<img src="docs/images/graphics-en.png" width="410" alt="The Graphics page"> <img src="docs/images/online-en.png" width="410" alt="The Online page">
</div>

### Keys in the game

| Key | What it opens |
|---|---|
| **F10** | Graphics and controller settings |
| **F9** | Performance panel |
| **F7** | First person |
| **F5** | Character menu, with Protagonist Swap on |
| **F4** | Cheats menu, with the Cheats page on |

## Requirements

- Windows 10 (19045) or Windows 11, 64-bit, and a CPU with AVX2
- An NVIDIA GeForce RTX card is recommended. AMD Radeon works too, still experimental
- 32 GB of RAM, and a Windows page file of 16 to 48 GB on an SSD
- NVIDIA Control Panel → Manage 3D Settings → **Shader Cache Size → Unlimited**
- For DLSS 5: an RTX card and NVIDIA driver 610.88 or newer

Frame generation works by itself on RTX 40 and 50, and through MFG Unlocker on RTX 20 and 30. FSR's works on any card.

<details>
<summary><b>Playing online</b></summary>

- **With a Steam code:** the host sends the code, and friends type it in **Join**. Steam must be open and signed in for everyone.
- **With an address:** Sunline asks the host's router to open port 7788 by itself (UPnP) and shows the address to send.
- **Public servers:** the list of servers open now. One click joins.
- Everyone needs the same version of Sunline. The first time, Windows asks about the network: choose **Allow**.
- The game plays on a copy of your saves. Your story saves never change.

</details>

<details>
<summary><b>What Sunline downloads, and what it changes</b></summary>

Sunline downloads only what you choose: the Arabic translation and dialects, Mandy's voice, the DLSS 5 file, and its own
updates. Each is checked before it is used.

The game folder changes only when you ask: when you install the Arabic translation, which keeps the original files, or
when you let Sunline repair a damaged file from your own copy.

</details>

<details>
<summary><b>What's in the folder</b></summary>

| Path | What it is |
|---|---|
| `Sunline.exe` | The launcher |
| The engine's folder | Sunline Engine 5.0 and 4.0, with Microsoft's D3D12, NVIDIA's DLSS and Streamline, AMD's FSR and SDL3 |
| `mods\` | The mods of the Mods and Cheats pages |
| `online\` | The online server and client |
| `mandy-voice\`, `mfg-unlocker\` | Mandy's voice, and frame generation on older RTX cards |
| `patches\`, `setup\` | Our engine patch and the scripts that build it |
| `logs\`, `launcher.json` | Logs and your settings, made at the first start |

</details>

<details>
<summary><b>Building from source</b></summary>

- **Launcher:** install Rust, then run `source\build.bat`.
- **Engine:** needs Git, Rust and the Visual Studio C++ build tools. Put `Sunline-Engine-4.0-source.zip` from the
  [release page](../../releases/latest) in a folder named `Engine Source` and run `setup\setup-engine.bat`. It checks the source, applies
  `patches\sunline-engine.patch` (v3b) and builds it.
  Then the same with `Sunline-Engine-5.0-source.zip`, `setup\setup-engine5.bat` and `patches\sunline-engine-5.patch`.
- **Mods:** each has its steps in `mods-source\<mod>\SUNLINE.md`.
- `old-engines\` keeps the patches and scripts of engines Sunline no longer uses.

</details>

## Licence and credits

Sunline is **GPL-3.0-or-later**. It stands on the work of others:

- **Engine:** free software under GPL-3.0. Its makers are named in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), and its source is on the release page
- **Earlier engines:** CNF (larp) by gamingwithhomie, Darner and VIctory by their authors, and VIctory-Hydra by ToLIManl
- **Arabic translation:** Kindiboy (enmaworld.com). Dialects by DVR Launcher and ERROR404
- **Online:** VI:MP
- **Mods:** Kerosene and ViceHook, Protagonist Swap by Sweet-Victory, Better Speedometer by Pranav Yannam, Mandy's voice by JoJohanse, and MFG Unlocker by Michael Robles

Every component, its version and its licence are in **[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)**. Sunline is not made or
endorsed by NVIDIA, AMD, Microsoft or the game's publisher.

---

<div dir="rtl">

## بالعربية

**Sunline** مشغّل لنظام ويندوز يشغّل نسختك من اللعبة (Xbox Series) على الكمبيوتر، بالعربية والإنجليزية، على محرك **Sunline Engine 5.0**.

**[التحميل](../../releases/latest)** · **[الجديد في هذا الإصدار](RELEASE-NOTES.md)** · **[ما الذي تغيّر في المحرك](WHAT-CHANGED.md)**

<div align="center">
<img src="docs/images/home-ar.png" width="820" alt="الصفحة الرئيسية في Sunline">
</div>

<br>

> ⚠️ **البرنامج تجريبي.** لا يحتوي على أي ملف من اللعبة، ويلزم أن تكون لديك نسختك القانونية (Xbox Series 1.0.2.1).

### طريقة اللعب

1. حمّل `Sunline-v3.0-bN.zip` من صفحة **[الإصدارات](../../releases/latest)** وفك ضغطه في أي مكان، والأفضل على SSD.
2. افتح `Sunline.exe` واختر مجلد اللعبة. يتعرّف Sunline على الكرت بنفسه.
3. اختر وضعًا جاهزًا من **الرسوم والأداء** ثم اضغط **تشغيل**.

- **أول تشغيل** يجهّز الشيدرز قبل ظهور نافذة اللعبة مع شريط تقدّم، والمرات التالية سريعة.
- **للتحديث** اضغط **التحديثات** داخل Sunline، وتبقى إعداداتك وحفظك كما هي.
- **إذا حذّرك ويندوز** فاضغط **مزيد من المعلومات ← التشغيل على أي حال**، لأن البرنامج غير موقّع.

### ماذا يقدّم

| القسم | ما يقدّمه |
|---|---|
| **الرسوم والأداء** | أوضاع جاهزة: أداء، وSeries S، وSeries X، وجودة عالية، و«إعداداتي». وDLSS وFSR وتوليد الإطارات وتتبع الأشعة وDLSS 5، وكل إعدادات المحرك مع بحث |
| **داخل اللعبة** | قائمة الإعدادات ولوحة الأداء بالعربية أو الإنجليزية |
| **التعريب** | التعريب الكامل بالفصحى، أو اللهجة السعودية أو المصرية (للكبار فقط) |
| **الأونلاين** | استضف، أو انضم إلى صديقك، أو ادخل سيرفرًا عامًا. كود Steam لا يحتاج إلى فتح منفذ |
| **المودات** | تبديل الشخصية، وعدّاد السرعة، واتساع الكاميرا، ومودات من عندك |
| **الغش** | أوضاع جاهزة ومفاتيح منفصلة، في القصة والأونلاين |
| **التخزين** | أكمل اللعب بحفظك من مشغّل آخر في جهازك، وارجع إلى وقت سابق متى أردت |
| **الحماية** | يفحص ملفات اللعبة ويصلحها من نسختك |

<div align="center">
<img src="docs/images/graphics-ar.png" width="410" alt="صفحة الرسوم والأداء"> <img src="docs/images/arabic-ar.png" width="410" alt="صفحة التعريب">
<img src="docs/images/online-ar.png" width="410" alt="صفحة الأونلاين"> <img src="docs/images/mods-ar.png" width="410" alt="صفحة المودات">
</div>

### مفاتيح داخل اللعبة

| المفتاح | ما يفتحه |
|---|---|
| **F10** | إعدادات الرسوم ويد التحكم |
| **F9** | لوحة الأداء |
| **F7** | منظور الشخص الأول |
| **F5** | قائمة الشخصيات، عند تفعيل «تبديل الشخصية» |
| **F4** | قائمة الغش، عند تفعيل صفحة الغش |

### المتطلبات

- ويندوز 10 (19045) أو ويندوز 11، بنسخة 64 بت، ومعالج يدعم AVX2
- يُفضّل كرت NVIDIA GeForce RTX. وتعمل كروت AMD Radeon أيضًا، ودعمها ما زال تجريبيًا
- رام 32 غيغابايت، وملف ترحيل من 16 إلى 48 غيغابايت على SSD
- لوحة تحكم NVIDIA ← ‏Manage 3D Settings ← اجعل **Shader Cache Size** على **Unlimited**
- لخيار DLSS 5: كرت RTX وتعريف NVIDIA بالإصدار 610.88 أو أحدث

<details>
<summary><b>اللعب مع أصدقائك</b></summary>

- **بكود Steam:** يرسل المستضيف الكود، ويكتبه الأصدقاء في **انضمام**. يلزم أن يكون Steam مفتوحًا ومسجّل الدخول عند الجميع.
- **بالعنوان:** يطلب Sunline من راوتر المستضيف فتح المنفذ 7788 بنفسه (UPnP)، ويعرض العنوان الذي ترسله.
- **سيرفرات عامة:** قائمة بالسيرفرات المفتوحة الآن، وتدخل أحدها بضغطة.
- يلزم أن يكون إصدار Sunline نفسه عند الجميع. وفي أول مرة يسألك ويندوز عن الشبكة، فاختر **السماح**.
- اللعب على نسخة من حفظك، ولا يتغيّر حفظ القصة.

</details>

<details>
<summary><b>ما ينزّله Sunline وما يغيّره</b></summary>

ينزّل Sunline ما تختاره فقط: التعريب واللهجات، وصوت ماندي، وملف DLSS 5، وتحديثاته. ويتحقق من كل ملف قبل استخدامه.

ولا يتغيّر مجلد اللعبة إلا بطلبك: عند تثبيت التعريب، ويحتفظ بالملفات الأصلية، أو عند إصلاح ملف تالف من نسختك.

</details>

الحقوق والرخص في **[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)**، ورخصة Sunline هي GPL-3.0.

</div>
