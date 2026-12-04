use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// One of our patches, shown with an on/off switch in Advanced > Patches. `env` holds the variables
/// it sets when on; when off they are left out, so VIctory-NVIDIA's own default applies.
pub struct Patch {
    pub key: &'static str,
    pub en: &'static str,
    pub ar: &'static str,
    pub desc_en: &'static str,
    pub desc_ar: &'static str,
    pub env: &'static [(&'static str, &'static str)],
    /// The variables it sets when off (empty: none, the engine's own default).
    pub env_off: &'static [(&'static str, &'static str)],
    pub default_on: bool,
    /// Measured to cause problems here: shown with a warning.
    pub risky: bool,
}

#[rustfmt::skip]
pub const PATCHES: &[Patch] = &[
    Patch { key: "skip_intro", en: "Skip the intro movies", ar: "تخطّي فيديوهات البداية",
        desc_en: "The 4K intro movies are skipped. One of them stayed open and the game waited on its loading screen.",
        desc_ar: "يتخطّى فيديوهات البداية (4K). واحد منها كان يعلق واللعبة تنتظر في شاشة التحميل.",
        env: &[("VICTORY_SKIP_BINK", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "steady_vram", en: "Steady card memory budget", ar: "تثبيت مساحة ذاكرة الكرت",
        desc_en: "Windows moved the card memory the game may use up and down 2,924 times in one 16-minute session, and every move changed which textures were made or let go: stutter. Now the lowest budget given is kept.",
        desc_ar: "ويندوز كان يغيّر مساحة ذاكرة الكرت المسموحة للعبة 2,924 مرة في جلسة 16 دقيقة، وكل تغيير يغيّر التكسترات اللي تنبني أو تنشال ويسبب تقطيع. الحين تثبت على أقل مساحة أعطاها.",
        env: &[("VICTORY_VRAM_STEADY", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "present_sent", en: "Smoother frame generation", ar: "توليد إطارات أنعم",
        desc_en: "With DLSS frame generation the frame is presented by the sending thread: frames late by 10 ms or more fell from 31-43 % to 15-28 % and the flicker went away (Darner's measurement). Only with frame generation on.",
        desc_ar: "مع توليد إطارات DLSS، الخيط اللي يرسل للكرت هو اللي يعرض الفريم: الفريمات المتأخرة 10 ملي ثانية أو أكثر نزلت من 31-43% إلى 15-28% وراح الوميض (قياس Darner). يشتغل بس مع توليد الإطارات.",
        env: &[("VICTORY_PRESENT_SENT", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "ring_guard", en: "Startup crash guard", ar: "حماية من كراش البداية",
        desc_en: "Holds back one call of the game's first frame until its ring buffer is set up: an occasional crash at start on fast SSDs (from VIctory-Hydra). Checked byte for byte; left out if the game file differs.",
        desc_ar: "يأخّر استدعاء واحد في أول فريم لين ما تجهز ذاكرة اللعبة: كان فيه كراش أحياناً في البداية مع الـSSD السريعة (من VIctory-Hydra). يتحقق من الكود قبل التطبيق، وإذا ملف اللعبة مختلف ما يطبقه.",
        env: &[("VICTORY_RING_INIT_GUARD", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "no_shader_freeze", en: "Skip, don't freeze, for a new shader", ar: "تخطّي بدل التجميد عند شيدر جديد",
        desc_en: "When the game meets a shader not built yet, it waits for it (up to 10 s): the 1-2 s freezes in new places. On: such draws are skipped for a few frames instead (full-screen passes wait at most 150 ms), so a building or trees may be missing for a moment instead of a freeze.",
        desc_ar: "لما اللعبة تقابل شيدر ما انبنى، تنتظره (لين 10 ثواني): هذا سبب التجميد ثانية أو ثانيتين في الأماكن الجديدة. التشغيل: يتخطّى الرسم كم فريم بدل الانتظار (الطبقات اللي تغطي الشاشة تنتظر 150 ملي ثانية كحد أقصى)، فممكن مبنى أو أشجار تختفي لحظة بدل التجميد.",
        env: &[("VICTORY_PIPELINE_WAIT_ALL", "0"), ("VICTORY_SCREEN_WAIT_MS", "150")], env_off: &[], default_on: false, risky: false },
    Patch { key: "gray_stand_in", en: "Gray stand-in for late textures", ar: "تكستر رمادي بدل التكستر المتأخر",
        desc_en: "A texture not loaded yet is drawn gray instead of black or green. Good for 8 GB cards. On an RTX 4070 Ti it drew smoke and particles as gray triangles, so it is off unless you choose it.",
        desc_ar: "التكستر اللي ما تحمّل بعد ينرسم رمادي بدل أسود أو أخضر. مفيد لكروت 8 جيجا. على 4070 Ti خلّى الدخان والمؤثرات مثلثات رمادية، عشان كذا مطفي إلا إذا اخترته.",
        env: &[], env_off: &[("VICTORY_NEUTRAL_VIEWS", "0")], default_on: false, risky: false },
    Patch { key: "submit_split", en: "Split sending to the card (faster, test)", ar: "تقسيم الإرسال للكرت (أسرع، تجربة)",
        desc_en: "Sends the game's work in parts with a present queue: submit time 43.4 to 27.3 ms and long frames 8.5 to 2.2 a second in one player's run. Darner turned it off because distant trees flickered now and then.",
        desc_ar: "يرسل شغل اللعبة للكرت على أجزاء مع طابور عرض: وقت الإرسال نزل من 43.4 إلى 27.3 ملي ثانية والفريمات الطويلة من 8.5 إلى 2.2 بالثانية عند لاعب. Darner طفاه لأن الأشجار البعيدة كانت تختفي أحياناً.",
        env: &[("VICTORY_SUBMIT_SPLIT", "1"), ("VICTORY_PRESENT_QUEUE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "ask_line", en: "Ask Windows about written memory ahead (test)", ar: "سؤال ويندوز عن الذاكرة مسبقاً (تجربة)",
        desc_en: "The submitting thread spends 7-8 ms a frame here asking Windows which memory the game wrote (measured on this PC). A helper thread asks ahead for the submissions waiting in line, so the thread the frame waits for asks less. Darner's own switch, not measured yet: the performance lab compares it.",
        desc_ar: "خيط الإرسال يقضي 7-8 ملي ثانية كل فريم يسأل ويندوز وش الذاكرة اللي تغيّرت (مقاس على جهازك). خيط مساعد يسأل مسبقاً للأوامر اللي بالطابور، فيخف الشغل على الخيط اللي الفريم ينتظره. مفتاح من Darner ما انقاس بعد: مختبر الأداء يقارنه.",
        env: &[("VICTORY_ASK_LINE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "ask_fast", en: "Ask without resetting (test)", ar: "السؤال بدون إعادة ضبط (تجربة)",
        desc_en: "The submitting thread asks which pages were written without resetting them; a helper resets them after. Each reset makes every processor core stop for a moment, so asking without it is cheaper when all cores are busy. Darner's own switch, not measured yet.",
        desc_ar: "خيط الإرسال يسأل عن الصفحات المكتوبة بدون ما يصفّرها، وخيط مساعد يصفّرها بعدين. كل تصفير يوقف كل أنوية المعالج لحظة، فالسؤال بدونه أرخص لما تكون الأنوية مشغولة. مفتاح من Darner ما انقاس بعد.",
        env: &[("VICTORY_ASK_FAST", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "fast_publish", en: "Lock-free texture checks (test)", ar: "فحص التكسترات بدون قفل (تجربة)",
        desc_en: "Clean memory blocks are read without the guards' lock: +0.3 to +0.9 fps and 2.5 GB less memory on one PC. If textures look wrong, turn it off.",
        desc_ar: "يقرأ حالة الذاكرة بدون قفل: +0.3 إلى +0.9 فريم و2.5 جيجا ذاكرة أقل على جهاز. إذا طلعت تكسترات غلط طفّه.",
        env: &[("VICTORY_FAST_PUBLISH", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "hw_rt", en: "Real ray tracing on the card (experimental)", ar: "تتبع أشعة حقيقي بالكرت (تجريبي)",
        desc_en: "The game's ray tracing on the card's RT cores (DXR) instead of the light estimate. Better light and reflections, much slower.",
        desc_ar: "تتبّع أشعة اللعبة على أنوية RT في الكرت بدل الإضاءة التقديرية. إضاءة وانعكاسات أحلى، بس أبطأ بكثير.",
        env: &[("VICTORY_HW_RT", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "cut_tables", en: "Remake tables after cut lists (Whiplash, test)", ar: "إعادة بناء الجداول بعد القطع (Whiplash، تجربة)",
        desc_en: "The part of a draw list after a cut makes its descriptor tables again. For drawing faults after cuts; costs a little.",
        desc_ar: "الجزء اللي بعد القطع في قائمة الرسم يبني جداوله من جديد. لأخطاء الرسم بعد القطع، ويكلّف شوي.",
        env: &[("VICTORY_CUT_TABLES", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "list_alias_exact", en: "Exact shared-texture reads (Whiplash, test)", ar: "قراءة دقيقة للتكسترات المشتركة (Whiplash، تجربة)",
        desc_en: "A view of a shared (aliased) texture is made readable again even when the list thinks it is ready: no stale copies.",
        desc_ar: "التكستر المشترك ينقرأ من جديد حتى لو القائمة تحسبه جاهز: ما يطلع نسخة قديمة.",
        env: &[("VICTORY_LIST_ALIAS_EXACT", "1")], env_off: &[], default_on: false, risky: false },
];


/// Built into our VIctory-NVIDIA build (nv-ours.patch): always on, listed for information.
#[rustfmt::skip]
pub const BUILT_IN: &[(&str, &str, &str, &str)] = &[
    ("Engine quality settings (VIctory-Hydra)", "إعدادات جودة المحرك (VIctory-Hydra)",
     "Detail distance, shadow resolution, light shafts, small far objects, car detail, trees and grass shadows: the game's own settings, changed in its code before it starts. Every place is checked byte for byte against the game's file and left alone if it differs.", "مسافة التفاصيل، دقة الظلال، أشعة الضوء، الأشياء الصغيرة البعيدة، تفاصيل السيارات، الأشجار وظلال العشب: إعدادات اللعبة نفسها تتغيّر في كودها قبل ما تبدأ. كل مكان يتحقق منه بايت ببايت، وإذا ملف اللعبة مختلف ما يتغيّر."),
    ("DLSS black screen fix", "إصلاح الشاشة السوداء مع DLSS",
     "When the driver gives no DLSS mode for the picture size, DLAA is used instead of a black screen.", "إذا التعريف ما أعطى وضع DLSS يناسب دقة الصورة، يستخدم DLAA بدل الشاشة السوداء."),
    ("Launcher script fix", "إصلاح سكربت التشغيل",
     "The launch script keeps going when Darner writes its normal messages (they stopped it before).", "سكربت التشغيل يكمل لما Darner يكتب رسايله العادية (كانت توقّفه قبل)."),
];


/// Every variable a patch can set: removed from the F1 file before the enabled ones are written.
/// Switches older Sunline versions wrote into the F1 file and no longer write: taken out of it.
/// The memory manager off (SLOT_EVICT/ALLOCATOR_TRIM/BUDGET_PACK=0) stopped the game at startup
/// on VIctory-NVIDIA 2026.11.29 (int3 at victory-image+0x31f50); LOAD_FIRST is gone from it.
pub const RETIRED_KEYS: &[&str] = &["VICTORY_SLOT_EVICT", "VICTORY_ALLOCATOR_TRIM", "VICTORY_BUDGET_PACK", "VICTORY_LOAD_FIRST"];

pub fn patch_keys() -> impl Iterator<Item = &'static str> {
    PATCHES.iter().flat_map(|p| p.env.iter().chain(p.env_off.iter()).map(|&(k, _)| k))
}

/// Whether a patch is on: chosen in Sunline, else its default.
pub fn patch_on(chosen: &BTreeMap<String, bool>, key: &str) -> bool {
    chosen
        .get(key)
        .copied()
        .unwrap_or_else(|| PATCHES.iter().find(|p| p.key == key).is_some_and(|p| p.default_on))
}

/// The variables of the patches that are on.
pub fn fixed(chosen: &BTreeMap<String, bool>) -> Vec<(&'static str, &'static str)> {
    PATCHES
        .iter()
        .flat_map(|p| if patch_on(chosen, p.key) { p.env.iter().copied() } else { p.env_off.iter().copied() })
        .collect()
}

/// The defaults, for the tests.
#[cfg(test)]
pub fn default_fixed() -> Vec<(&'static str, &'static str)> {
    fixed(&BTreeMap::new())
}

/// A setting of the game's F1 menu, chosen in Sunline: its variable, section, name (English, Arabic),
/// a short description, and its values (value, English, Arabic). The first value is ours (the same
/// as the F1 menu's start values).
pub struct GameItem {
    pub var: &'static str,
    pub section: u8,
    pub en: &'static str,
    pub ar: &'static str,
    pub desc_en: &'static str,
    pub desc_ar: &'static str,
    pub values: &'static [(&'static str, &'static str, &'static str)],
}

/// Section names: (English, Arabic).
pub const SECTIONS: &[(&str, &str)] = &[
    ("Graphics", "الرسوم"),
    ("Display and controls", "العرض والتحكم"),
    ("Lighting", "الإضاءة"),
    ("Engine quality", "جودة المحرك"),
];

const ON_OFF: &[(&str, &str, &str)] = &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")];
const OFF_ON: &[(&str, &str, &str)] = &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")];

#[rustfmt::skip]
pub const GAME_ITEMS: &[GameItem] = &[
    // Graphics
    GameItem { var: "VICTORY_MENU_CONSOLE", section: 0, en: "Console", ar: "نسخة الجهاز",
        desc_en: "Which Xbox the game thinks it runs on. Series X has more detail; Series S is lighter.", desc_ar: "أي جهاز Xbox تحسب اللعبة إنها شغّالة عليه. Series X تفاصيل أكثر، و Series S أخف.",
        values: &[("series-s", "Series S (lighter)", "Series S (أخف)"), ("series-x", "Series X (more detail)", "Series X (تفاصيل أكثر)")] },
    GameItem { var: "VICTORY_MENU_RES", section: 0, en: "Series X picture", ar: "دقة الصورة على Series X",
        desc_en: "The size the game draws at on Series X.", desc_ar: "الدقة اللي ترسم فيها اللعبة على Series X.",
        values: &[("1440", "2560x1440", "2560x1440"), ("1080to1440", "1080p to 1440p (lighter)", "من 1080p إلى 1440p (أخف)"), ("4k", "3840x2160 (heaviest)", "3840x2160 (الأثقل)")] },
    GameItem { var: "VICTORY_MENU_S_RES", section: 0, en: "Series S picture", ar: "دقة الصورة على Series S",
        desc_en: "The size the game draws at on Series S; the picture shown is 1920x1080. Other than 720 sets the DLSS mode.", desc_ar: "الدقة اللي ترسم فيها اللعبة على Series S، والصورة المعروضة 1920x1080. أي خيار غير 720 يغيّر وضع DLSS.",
        values: &[("540", "960x540 (fastest)", "960x540 (الأسرع)"), ("720", "1280x720 (the game's)", "1280x720 (دقة اللعبة)"), ("1080", "1920x1080 (DLAA)", "1920x1080 (DLAA)"), ("626", "1113x626", "1113x626")] },
    GameItem { var: "VICTORY_MENU_DLSS", section: 0, en: "DLSS", ar: "DLSS",
        desc_en: "NVIDIA's upscaler: draws smaller and rebuilds a sharp picture. Quality looks best; Performance is fastest.", desc_ar: "تقنية NVIDIA لرفع الدقة: ترسم بدقة أقل وتعيد بناء صورة حادة. الجودة أوضح، والأداء أسرع.",
        values: &[("performance", "Performance", "الأداء"), ("quality", "Quality", "الجودة"), ("balanced", "Balanced", "متوازن"), ("dlaa", "DLAA (native, heaviest)", "DLAA (بدقة كاملة، الأثقل)"), ("off", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_DLSS_PRESET", section: 0, en: "DLSS model", ar: "نموذج DLSS",
        desc_en: "Which DLSS model (preset) is used. Auto: M for Performance, L for Ultra Performance, K for the rest (Darner's tested pick).", desc_ar: "أي نموذج (Preset) يستخدمه DLSS. تلقائي: M للأداء، وL للأداء الفائق، وK للباقي (اختيار Darner المجرّب).",
        values: &[("auto", "Auto", "تلقائي"), ("", "Driver's choice", "اختيار التعريف"), ("k", "K", "K"), ("l", "L", "L"), ("m", "M", "M"), ("j", "J", "J")] },
    GameItem { var: "VICTORY_MENU_FRAMEGEN", section: 0, en: "Frame generation", ar: "توليد الإطارات",
        desc_en: "Adds generated frames between real ones: smoother picture, slightly more input delay. More than 2x needs an RTX 50.", desc_ar: "يضيف إطارات مولّدة بين الإطارات الحقيقية: حركة أنعم مع تأخير بسيط في الاستجابة. أكثر من 2x يحتاج RTX 50.",
        values: &[("2", "2x", "2x"), ("0", "Off", "إيقاف"), ("3", "3x", "3x"), ("4", "4x", "4x"), ("5", "5x", "5x"), ("6", "6x (most)", "6x (الأعلى)")] },
    GameItem { var: "VICTORY_MENU_FG_TYPE", section: 0, en: "Frame generation type", ar: "نوع توليد الإطارات",
        desc_en: "DLSS frame generation on RTX 40/50; AMD FSR 3 on older cards (2x only). Auto picks.", desc_ar: "توليد إطارات DLSS على RTX 40/50، و FSR 3 من AMD على الكروت الأقدم (2x بس). التلقائي يختار.",
        values: &[("dlss", "DLSS (RTX 40/50)", "DLSS (RTX 40/50)"), ("auto", "Auto", "تلقائي"), ("fsr", "FSR 3 (older cards)", "FSR 3 (للكروت الأقدم)")] },
    GameItem { var: "VICTORY_MFG_UNLOCKER", section: 0, en: "MFG Unlocker (RTX 20/30)", ar: "MFG Unlocker (RTX 20/30)",
        desc_en: "Someone else's mod (MFG Unlocker 1.7.2, comes with Sunline) for DLSS frame generation on RTX 20/30 cards. Auto: on by itself on those cards with frame generation on, and DLSS is used for it. NVIDIA does not support it and it was not tested with this game: if the picture breaks or the game stops, choose Off. Ignored on other cards.", desc_ar: "مود من طرف ثاني (MFG Unlocker 1.7.2، يجي مع Sunline) يشغّل توليد إطارات DLSS على كروت RTX 20/30. تلقائي: يشتغل لحاله على هالكروت إذا توليد الإطارات شغّال، ويستخدم DLSS. NVIDIA ما تدعمه وما انجرّب مع هاللعبة: إذا خربت الصورة أو وقفت اللعبة اختر إيقاف. ما له تأثير على الكروت الثانية.",
        values: &[("", "Auto (RTX 20/30)", "تلقائي (RTX 20/30)"), ("1", "On", "تشغيل"), ("0", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_MENU_FPS", section: 0, en: "Frame rate cap", ar: "الحد الأعلى للفريمات",
        desc_en: "The most frames a second. 30 is the game's own rate.", desc_ar: "أعلى عدد فريمات في الثانية. 30 هو معدل اللعبة الأصلي.",
        values: &[("120", "120", "120"), ("1000", "None", "بدون حد"), ("60", "60", "60"), ("30", "30 (the game's)", "30 (معدل اللعبة)")] },
    GameItem { var: "VICTORY_REFLEX", section: 0, en: "NVIDIA Reflex", ar: "NVIDIA Reflex",
        desc_en: "Lower input delay. Boost also keeps the card's clocks up.", desc_ar: "تأخير أقل في الاستجابة. Boost يخلي سرعة الكرت عالية كمان.",
        values: &[("on", "On", "تشغيل"), ("", "Off", "إيقاف"), ("boost", "Boost", "Boost")] },
    // Display and controls
    GameItem { var: "VICTORY_FULLSCREEN", section: 1, en: "Fullscreen (no border)", ar: "ملء الشاشة (بدون إطار)",
        desc_en: "The game fills the screen in a borderless window.", desc_ar: "اللعبة تملأ الشاشة في نافذة بدون إطار.",
        values: ON_OFF },
    GameItem { var: "VICTORY_FPS_LINE", section: 1, en: "FPS at the top", ar: "الفريمات أعلى الشاشة",
        desc_en: "Shows the frame rate at the top of the picture.", desc_ar: "يعرض عدد الفريمات أعلى الصورة.",
        values: &[("1", "On", "تشغيل"), ("0", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_PANEL", section: 1, en: "Stats panel (F3)", ar: "لوحة الإحصائيات (F3)",
        desc_en: "Shows the detailed stats panel from the start. F3 shows and hides it in the game.", desc_ar: "يعرض لوحة الإحصائيات المفصّلة من البداية. F3 يظهرها ويخفيها داخل اللعبة.",
        values: &[("0", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_MOUSE_CAPTURE", section: 1, en: "Mouse capture", ar: "حبس الماوس داخل اللعبة",
        desc_en: "Keeps the mouse pointer inside the game window.", desc_ar: "يبقي مؤشر الماوس داخل نافذة اللعبة.",
        values: OFF_ON },
    GameItem { var: "VICTORY_IME_ENGLISH", section: 1, en: "English keyboard", ar: "كيبورد إنجليزي",
        desc_en: "Switches the keyboard to English while the game has focus, so keys work with an Arabic layout.", desc_ar: "يحوّل الكيبورد للإنجليزي وأنت داخل اللعبة، عشان الأزرار تشتغل لو لغتك عربي.",
        values: OFF_ON },
    // Lighting
    GameItem { var: "VICTORY_AMBIENT", section: 2, en: "Light estimate", ar: "تقدير الإضاءة",
        desc_en: "Replaces the game's ray-traced indirect light with an estimate. Higher is brighter; off is darker indoors.", desc_ar: "يعوّض الإضاءة غير المباشرة (اللي تحتاج تتبّع الأشعة) بتقدير. الرقم الأعلى أفتح، والإيقاف يخلّي الأماكن المغلقة أظلم.",
        values: &[("0.8", "0.8", "0.8"), ("1", "1", "1"), ("0.5", "0.5", "0.5"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_AMBIENT_SPECULAR", section: 2, en: "Reflection estimate", ar: "تقدير الانعكاسات",
        desc_en: "Adds estimated reflections in place of ray-traced ones.", desc_ar: "يضيف انعكاسات تقديرية بدل انعكاسات تتبّع الأشعة.",
        values: ON_OFF },
    GameItem { var: "VICTORY_AMBIENT_AIR", section: 2, en: "Fog cap", ar: "حد الضباب",
        desc_en: "Limits how thick the fog gets without ray tracing.", desc_ar: "يحدّ كثافة الضباب بدون تتبّع الأشعة.",
        values: &[("1", "1", "1"), ("1.5", "1.5", "1.5"), ("0.75", "0.75", "0.75"), ("2", "2", "2"), ("", "None", "بدون حد")] },
    GameItem { var: "VICTORY_WATER_LIGHT", section: 2, en: "Water light", ar: "إضاءة الماء",
        desc_en: "Lights the water surface correctly.", desc_ar: "يضيء سطح الماء بشكل صحيح.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_BVH_BUILDER", section: 2, en: "Ray tracing (slow, broken)", ar: "تتبّع الأشعة (بطيء وفيه أخطاء)",
        desc_en: "The game's own ray tracing. Much slower and still broken; keep off.", desc_ar: "تتبّع الأشعة حق اللعبة. أبطأ بكثير وفيه أخطاء، خلّه مطفّى.",
        values: OFF_ON },
    // Engine quality (the game's own settings, patched before it starts; from VIctory-Hydra)
    GameItem { var: "VICTORY_LOD_SCALE", section: 3, en: "Detail distance (LOD)", ar: "مسافة التفاصيل (LOD)",
        desc_en: "How far buildings and objects keep their detail. Series S uses 0.50, Series X 0.75. Lower is faster; higher is sharper far away.", desc_ar: "لأي مسافة تحافظ المباني والأشياء على تفاصيلها. Series S تستخدم 0.50 وSeries X تستخدم 0.75. الأقل أسرع، والأعلى أوضح من بعيد.",
        values: &[("", "The game's", "حق اللعبة"), ("0.25", "0.25 (fastest)", "0.25 (الأسرع)"), ("0.35", "0.35", "0.35"), ("0.5", "0.50", "0.50"), ("0.75", "0.75", "0.75"), ("1.0", "1.00 (sharpest)", "1.00 (الأوضح)")] },
    GameItem { var: "VICTORY_LOW_SHADOWS", section: 3, en: "Shadow resolution", ar: "دقة الظلال",
        desc_en: "The size of the sun's shadow map. Lower is faster and softer.", desc_ar: "حجم خريطة ظلال الشمس. الأقل أسرع وظلاله أنعم.",
        values: &[("", "The game's", "حق اللعبة"), ("1024", "1024 (fastest)", "1024 (الأسرع)"), ("1280", "1280", "1280"), ("1536", "1536", "1536"), ("2048", "2048 (sharpest)", "2048 (الأوضح)")] },
    GameItem { var: "VICTORY_LOW_VOLUMETRIC", section: 3, en: "Light shafts and fog", ar: "أشعة الضوء والضباب",
        desc_en: "Low draws the volumetric light and fog at 128 px instead of 256: faster, a little blockier.", desc_ar: "المنخفض يرسم أشعة الضوء والضباب بدقة 128 بدل 256: أسرع وأخشن شوي.",
        values: &[("", "The game's", "حق اللعبة"), ("1", "Low (faster)", "منخفض (أسرع)")] },
    GameItem { var: "VICTORY_SMALL_CULL", section: 3, en: "Hide small far objects", ar: "إخفاء الأشياء الصغيرة البعيدة",
        desc_en: "Higher hides more small distant objects (1.0 is the game's). Faster, less clutter far away.", desc_ar: "الأعلى يخفي أشياء صغيرة بعيدة أكثر (1.0 حق اللعبة). أسرع، وأقل تفاصيل من بعيد.",
        values: &[("", "The game's (1.0)", "حق اللعبة (1.0)"), ("1.5", "1.5", "1.5"), ("2.0", "2.0", "2.0"), ("3.0", "3.0 (fastest)", "3.0 (الأسرع)")] },
    GameItem { var: "VICTORY_VEHICLE_LOD_BIAS", section: 3, en: "Car detail", ar: "تفاصيل السيارات",
        desc_en: "Higher uses simpler car models sooner.", desc_ar: "الأعلى يستخدم موديلات سيارات أبسط من مسافة أقرب.",
        values: &[("", "The game's", "حق اللعبة"), ("0.5", "+0.5 (simpler)", "+0.5 (أبسط)"), ("1.0", "+1.0 (simplest)", "+1.0 (الأبسط)")] },
    GameItem { var: "VICTORY_TREE_QUALITY", section: 3, en: "Tree quality", ar: "جودة الأشجار",
        desc_en: "The game's tree quality tier.", desc_ar: "مستوى جودة الأشجار في اللعبة.",
        values: &[("", "The game's", "حق اللعبة"), ("low", "Low", "منخفض"), ("med", "Medium", "متوسط"), ("high", "High", "عالي"), ("ultra", "Ultra", "ألترا")] },
    GameItem { var: "VICTORY_GRASS_SHADOWS", section: 3, en: "Grass shadows", ar: "ظلال العشب",
        desc_en: "Off: grass casts low-quality shadows. Faster in fields.", desc_ar: "إيقاف: ظلال العشب بجودة منخفضة. أسرع في الأماكن العشبية.",
        values: &[("", "The game's", "حق اللعبة"), ("0", "Low (faster)", "منخفض (أسرع)")] },
    GameItem { var: "VICTORY_SHADOW_EXTRAS", section: 3, en: "Glass and particle shadows", ar: "ظلال الزجاج والمؤثرات",
        desc_en: "Off: no tinted shadows through glass and no particle shadows. Faster.", desc_ar: "إيقاف: ما فيه ظلال ملوّنة من الزجاج ولا ظلال للمؤثرات. أسرع.",
        values: &[("", "The game's", "حق اللعبة"), ("0", "Off (faster)", "إيقاف (أسرع)")] },
];

/// The Series S picture sizes and the DLSS mode of each (the F1 menu keeps the two matched).
pub const S_MODES: &[(&str, &str)] = &[("1080", "dlaa"), ("720", "quality"), ("626", "balanced"), ("540", "performance")];

pub fn value<'a>(game: &'a BTreeMap<String, String>, var: &str) -> &'a str {
    game.get(var)
        .map(String::as_str)
        .or_else(|| {
            GAME_ITEMS
                .iter()
                .find(|item| item.var == var)
                .map(|item| item.values[0].0)
        })
        .unwrap_or_default()
}

pub fn option_visible(game: &BTreeMap<String, String>, key: &str) -> bool {
    match key {
        "VICTORY_MENU_RES" => value(game, "VICTORY_MENU_CONSOLE") == "series-x",
        "VICTORY_MENU_S_RES" => value(game, "VICTORY_MENU_CONSOLE") == "series-s",
        "VICTORY_MFG_UNLOCKER" => value(game, "VICTORY_MENU_FRAMEGEN") != "0",
        "VICTORY_MENU_FG_TYPE" => value(game, "VICTORY_MENU_FRAMEGEN") != "0",
        _ => true,
    }
}

pub fn adopt(game: &mut BTreeMap<String, String>, pending: &BTreeSet<String>, text: &str) {
    for line in text.lines() {
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let (key, val) = (key.trim(), val.trim());
        if !pending.contains(key)
            && GAME_ITEMS.iter().any(|item| {
                item.var == key
                    && item
                        .values
                        .iter()
                        .any(|(candidate, _, _)| *candidate == val)
            })
        {
            game.insert(key.into(), val.into());
        }
    }
}

pub fn render_menu(game: &BTreeMap<String, String>, fixed: &[(&str, &str)], text: &str) -> String {
    let ours = GAME_ITEMS
        .iter()
        .filter(|item| item.section != ENGINE_QUALITY)
        .map(|item| (item.var, value(game, item.var)))
        .chain(fixed.iter().copied())
        .collect::<Vec<_>>();
    let mut output = Vec::new();
    for line in text.lines() {
        let key = line
            .split_once('=')
            .map(|(key, _)| key.trim())
            .unwrap_or("");
        if ours.iter().any(|(ours, _)| *ours == key) || patch_keys().any(|k| k == key) || RETIRED_KEYS.contains(&key) {
            continue;
        }
        output.push(line.into());
    }
    output.extend(
        ours.into_iter()
            .map(|(key, value)| format!("{key}={value}")),
    );
    output.join("\r\n") + "\r\n"
}

pub fn write_settings_file(path: &Path, contents: &str) -> io::Result<()> {
    let temporary = path.with_extension(format!("sunline-{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let written = file
        .write_all(contents.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependent_options_follow_console_and_frame_generation_changes() {
        let mut game = BTreeMap::new();
        // Series S is the default: its picture size is shown, Series X's is not.
        assert!(option_visible(&game, "VICTORY_MENU_S_RES"));
        assert!(!option_visible(&game, "VICTORY_MENU_RES"));
        assert!(option_visible(&game, "VICTORY_MENU_FG_TYPE"));
        game.insert("VICTORY_MENU_CONSOLE".into(), "series-s".into());
        game.insert("VICTORY_MENU_FRAMEGEN".into(), "0".into());
        assert!(!option_visible(&game, "VICTORY_MENU_RES"));
        assert!(!option_visible(&game, "VICTORY_MENU_FG_TYPE"));
        assert!(option_visible(&game, "VICTORY_MENU_DLSS"));
    }

    #[test]
    fn launcher_changes_survive_an_old_f1_file_and_other_f1_values_load() {
        let mut game = BTreeMap::new();
        let pending = BTreeSet::from(["VICTORY_MENU_FPS".to_string()]);
        game.insert("VICTORY_MENU_FPS".into(), "60".into());
        let text =
            "VICTORY_MENU_FPS=120\nVICTORY_MENU_DLSS=balanced\nVICTORY_MENU_CONSOLE=unknown\n";
        adopt(&mut game, &pending, text);
        assert_eq!(value(&game, "VICTORY_MENU_FPS"), "60");
        assert_eq!(value(&game, "VICTORY_MENU_DLSS"), "balanced");
        assert_eq!(value(&game, "VICTORY_MENU_CONSOLE"), "series-s");
        adopt(&mut game, &BTreeSet::new(), text);
        assert_eq!(value(&game, "VICTORY_MENU_FPS"), "120");
    }

    #[test]
    fn f1_file_keeps_user_keys_and_contains_every_menu_option_and_fix_once() {
        let game = BTreeMap::from([("VICTORY_MENU_FPS".into(), "60".into())]);
        let text =
            "# user note\nVICTORY_TEST_CUSTOM=yes\nVICTORY_MENU_FPS=120\nVICTORY_SLOT_EVICT=1\n";
        let output = render_menu(&game, &default_fixed(), text);
        assert!(output.contains("# user note"));
        assert!(output.contains("VICTORY_TEST_CUSTOM=yes"));
        assert!(output.contains("VICTORY_MENU_FPS=60"));
        for key in GAME_ITEMS
            .iter()
            .filter(|item| item.section != ENGINE_QUALITY)
            .map(|item| item.var)
            .chain(default_fixed().iter().map(|&(key, _)| key))
        {
            assert_eq!(
                output
                    .lines()
                    .filter(|line| line.starts_with(&format!("{key}=")))
                    .count(),
                1
            );
        }
        for (key, expected) in default_fixed() {
            assert!(output
                .lines()
                .any(|line| line == format!("{key}={expected}")));
        }
        assert_eq!(render_menu(&game, &default_fixed(), &output), output);
    }

    #[test]
    fn a_patch_switched_off_leaves_the_f1_file() {
        let game = BTreeMap::new();
        let off = BTreeMap::from([("skip_intro".to_string(), false)]);
        let text = "VICTORY_SLOT_EVICT=0\nVICTORY_BUDGET_PACK=0\nVICTORY_TEST_CUSTOM=yes\nVICTORY_SKIP_BINK=1\n";
        let output = render_menu(&game, &fixed(&off), text);
        assert!(!output.contains("VICTORY_SLOT_EVICT"));
        assert!(!output.contains("VICTORY_BUDGET_PACK"));
        assert!(output.contains("VICTORY_TEST_CUSTOM=yes"));
        assert!(!output.contains("VICTORY_SKIP_BINK"));
        assert!(!output.contains("VICTORY_LOAD_FIRST"));
        // The gray stand-in off (the default) says so to Darner.
        assert!(fixed(&BTreeMap::new()).contains(&("VICTORY_NEUTRAL_VIEWS", "0")));
    }

    #[test]
    fn engine_quality_goes_to_set_not_the_file_and_keys_turn_into_darner_names() {
        let mut game = BTreeMap::new();
        assert!(engine_quality(&game).is_empty());
        game.insert("VICTORY_LOD_SCALE".to_string(), "0.35".to_string());
        game.insert("VICTORY_LOW_SHADOWS".to_string(), "1280".to_string());
        assert_eq!(engine_quality(&game), vec![("VICTORY_LOD_SCALE", "0.35".to_string()), ("VICTORY_LOW_SHADOWS", "1280".to_string())]);
        let out = render_menu(&game, &[], "");
        assert!(!out.contains("LOD_SCALE") && !out.contains("LOW_SHADOWS"));
        let darner = keys_to_darner(&out);
        assert!(darner.contains("DARNER_MENU_CONSOLE=series-s") && !darner.contains("VICTORY_"));
        assert_eq!(keys_to_victory("DARNER_MENU_FPS=60\r\n# x"), "VICTORY_MENU_FPS=60\r\n# x");
    }

    #[test]
    fn writes_and_replaces_menu_file() -> io::Result<()> {
        let directory = std::env::temp_dir().join(format!("sunline-menu-{}", std::process::id()));
        fs::create_dir(&directory)?;
        let path = directory.join("victory-settings.txt");
        write_settings_file(&path, "VICTORY_MENU_FPS=120\r\n")?;
        write_settings_file(&path, "VICTORY_MENU_FPS=60\r\n")?;
        assert_eq!(fs::read_to_string(&path)?, "VICTORY_MENU_FPS=60\r\n");
        assert_eq!(fs::read_dir(&directory)?.count(), 1);
        fs::remove_file(path)?;
        fs::remove_dir(directory)
    }
}

/// The section of the engine's quality settings: passed to darner.exe as `--set`, not written to
/// the F1 menu's file.
pub const ENGINE_QUALITY: u8 = 3;

/// The engine quality settings chosen (left out: the game's own).
pub fn engine_quality(game: &BTreeMap<String, String>) -> Vec<(&'static str, String)> {
    GAME_ITEMS
        .iter()
        .filter(|item| item.section == ENGINE_QUALITY)
        .filter_map(|item| {
            let v = value(game, item.var);
            (!v.is_empty()).then(|| (item.var, v.to_string()))
        })
        .collect()
}

/// The F1 file's lines with Darner's names turned into ours (`DARNER_X` to `VICTORY_X`).
pub fn keys_to_victory(text: &str) -> String {
    text.lines()
        .map(|l| match l.strip_prefix("DARNER_") {
            Some(rest) => format!("VICTORY_{rest}"),
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Ours turned into Darner's names for the F1 file.
pub fn keys_to_darner(text: &str) -> String {
    let mut out = text
        .lines()
        .map(|l| match l.strip_prefix("VICTORY_") {
            Some(rest) => format!("DARNER_{rest}"),
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\r\n");
    out.push_str("\r\n");
    out
}
