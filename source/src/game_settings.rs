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
        desc_ar: "يتخطّى فيديوهات البداية (4K)، إذ كان أحدها يعلق فتبقى اللعبة منتظرة في شاشة التحميل.",
        env: &[("VICTORY_SKIP_BINK", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "steady_vram", en: "Steady card memory budget", ar: "تثبيت مساحة ذاكرة البطاقة",
        desc_en: "Windows moved the card memory the game may use up and down 2,924 times in one 16-minute session, and every move changed which textures were made or let go: stutter. Now the lowest budget given is kept.",
        desc_ar: "كان ويندوز يغيّر مساحة ذاكرة البطاقة المسموح بها للعبة 2,924 مرة في جلسة مدتها 16 دقيقة، وكل تغيير يغيّر الخامات التي تُحمَّل أو تُزال فيسبب تقطيعًا. أما الآن فتثبت على أقل مساحة منحها.",
        env: &[("VICTORY_VRAM_STEADY", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "present_sent", en: "Smoother frame generation", ar: "توليد إطارات أنعم",
        desc_en: "With DLSS frame generation the frame is presented by the sending thread: frames late by 10 ms or more fell from 31-43 % to 15-28 % and the flicker went away (the engine's measurement). Only with frame generation on.",
        desc_ar: "مع توليد إطارات DLSS، يتولى خيط الإرسال إلى البطاقة عرضَ الإطار: فانخفضت الإطارات المتأخرة 10 مللي ثانية أو أكثر من 31-43% إلى 15-28% واختفى الوميض (بقياس المحرك). يعمل مع توليد الإطارات فقط.",
        env: &[("VICTORY_PRESENT_SENT", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "ring_guard", en: "Startup crash guard", ar: "حماية من الانهيار عند البدء",
        desc_en: "Holds back one call of the game's first frame until its ring buffer is set up: an occasional crash at start on fast SSDs (from VIctory-Hydra). Checked byte for byte; left out if the game file differs.",
        desc_ar: "يؤخّر استدعاءً واحدًا في الإطار الأول حتى تجهز ذاكرة اللعبة، إذ كان يحدث انهيار أحيانًا عند البدء مع أقراص SSD السريعة (من VIctory-Hydra). يتحقق من الشفرة قبل التطبيق، ولا يُطبَّق إذا كان ملف اللعبة مختلفًا.",
        env: &[("VICTORY_RING_INIT_GUARD", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "no_shader_freeze", en: "Skip, don't freeze, for a new shader", ar: "تخطّي بدل التجميد عند شيدر جديد",
        desc_en: "When the game meets a shader not built yet, it waits for it (up to 10 s): the 1-2 s freezes in new places. On: such draws are skipped for a few frames instead (full-screen passes wait at most 150 ms), so a building or trees may be missing for a moment instead of a freeze.",
        desc_ar: "عندما تصادف اللعبة شيدر لم يُبنَ بعد تنتظره (حتى 10 ثوانٍ)، وهذا سبب التجمّد لثانية أو ثانيتين في الأماكن الجديدة. عند التفعيل: يتخطى الرسم بضعة إطارات بدل الانتظار (والطبقات التي تغطي الشاشة تنتظر 150 مللي ثانية كحد أقصى)، فقد يختفي مبنى أو أشجار لحظةً بدل التجمّد.",
        env: &[("VICTORY_PIPELINE_WAIT_ALL", "0"), ("VICTORY_SCREEN_WAIT_MS", "150")], env_off: &[], default_on: false, risky: false },
    Patch { key: "gray_stand_in", en: "Gray stand-in for late textures", ar: "خامة رمادية بدل الخامة المتأخرة",
        desc_en: "A texture not loaded yet is drawn gray instead of black or green. Good for 8 GB cards. On an RTX 4070 Ti it drew smoke and particles as gray triangles, so it is off unless you choose it.",
        desc_ar: "الخامة التي لم تُحمَّل بعد تُرسم رمادية بدل السوداء أو الخضراء. مفيد لبطاقات 8 غيغابايت. على 4070 Ti جعل الدخان والمؤثرات مثلثات رمادية، لذا فهو معطّل ما لم تختره.",
        env: &[], env_off: &[("VICTORY_NEUTRAL_VIEWS", "0")], default_on: false, risky: false },
    Patch { key: "submit_split", en: "Split sending to the card (faster, test)", ar: "تقسيم الإرسال إلى البطاقة (أسرع، تجريبي)",
        desc_en: "Sends the game's work in parts with a present queue: submit time 43.4 to 27.3 ms and long frames 8.5 to 2.2 a second in one player's run. It is off by default because distant trees flickered now and then.",
        desc_ar: "يرسل عمل اللعبة إلى البطاقة على أجزاء مع طابور عرض: انخفض زمن الإرسال من 43.4 إلى 27.3 مللي ثانية، والإطارات الطويلة من 8.5 إلى 2.2 في الثانية لدى أحد اللاعبين. معطّل افتراضيًا لأن الأشجار البعيدة كانت تختفي أحيانًا.",
        env: &[("VICTORY_SUBMIT_SPLIT", "1"), ("VICTORY_PRESENT_QUEUE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "ask_line", en: "Ask Windows about written memory ahead (test)", ar: "سؤال ويندوز عن الذاكرة مسبقًا (تجريبي)",
        desc_en: "The submitting thread spends 7-8 ms a frame here asking Windows which memory the game wrote (measured on this PC). A helper thread asks ahead for the submissions waiting in line, so the thread the frame waits for asks less. A switch of the engine's own, not measured yet: the performance lab compares it.",
        desc_ar: "يقضي خيط الإرسال 7-8 مللي ثانية في كل إطار يسأل ويندوز عن الذاكرة التي تغيّرت (مقيسة على جهازك). يسأل خيط مساعد مسبقًا عن الأوامر المنتظرة في الطابور، فيخفّ العمل على الخيط الذي ينتظره الإطار. مفتاح من المحرك نفسه لم يُقَس بعد، ويقارنه مختبر الأداء.",
        env: &[("VICTORY_ASK_LINE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "ask_fast", en: "Ask without resetting (test)", ar: "الاستعلام دون إعادة ضبط (تجريبي)",
        desc_en: "The submitting thread asks which pages were written without resetting them; a helper resets them after. Each reset makes every processor core stop for a moment, so asking without it is cheaper when all cores are busy. A switch of the engine's own, not measured yet.",
        desc_ar: "يسأل خيط الإرسال عن الصفحات المكتوبة دون تصفيرها، ثم يصفّرها خيط مساعد لاحقًا. كل تصفير يوقف جميع أنوية المعالج لحظةً، فيكون الاستعلام دونه أقل كلفة حين تكون الأنوية مشغولة. مفتاح من المحرك نفسه لم يُقَس بعد.",
        env: &[("VICTORY_ASK_FAST", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "fast_publish", en: "Lock-free texture checks (test)", ar: "فحص الخامات دون قفل (تجريبي)",
        desc_en: "Clean memory blocks are read without the guards' lock: +0.3 to +0.9 fps and 2.5 GB less memory on one PC. If textures look wrong, turn it off.",
        desc_ar: "يقرأ حالة الذاكرة دون قفل: من +0.3 إلى +0.9 إطار و2.5 غيغابايت ذاكرة أقل على أحد الأجهزة. عطّله إذا ظهرت خامات خاطئة.",
        env: &[("VICTORY_FAST_PUBLISH", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "hw_rt", en: "Real ray tracing on the card (experimental)", ar: "تتبع أشعة حقيقي بالبطاقة (تجريبي)",
        desc_en: "The game's ray tracing on the card's RT cores (DXR) instead of the light estimate. Better light and reflections, much slower.",
        desc_ar: "تتبع الأشعة الخاص باللعبة على أنوية RT في البطاقة بدل الإضاءة التقديرية. إضاءة وانعكاسات أجمل، لكنه أبطأ بكثير.",
        env: &[("VICTORY_HW_RT", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "cut_tables", en: "Remake tables after cut lists (Whiplash, test)", ar: "إعادة بناء الجداول بعد القطع (Whiplash، تجريبي)",
        desc_en: "The part of a draw list after a cut makes its descriptor tables again. For drawing faults after cuts; costs a little.",
        desc_ar: "الجزء الذي يلي القطع في قائمة الرسم يبني جداوله من جديد. لعلاج أخطاء الرسم بعد القطع، وكلفته قليلة.",
        env: &[("VICTORY_CUT_TABLES", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "list_alias_exact", en: "Exact shared-texture reads (Whiplash, test)", ar: "قراءة دقيقة للخامات المشتركة (Whiplash، تجريبي)",
        desc_en: "A view of a shared (aliased) texture is made readable again even when the list thinks it is ready: no stale copies.",
        desc_ar: "تُقرأ الخامة المشتركة من جديد حتى لو عدّتها القائمة جاهزة، فلا تظهر نسخة قديمة.",
        env: &[("VICTORY_LIST_ALIAS_EXACT", "1")], env_off: &[], default_on: false, risky: false },
    // From CNF (ported into Darner, off there): aimed at the CPU, which is the limit here. Not measured yet.
    Patch { key: "record_threads", en: "8 drawing threads instead of 5 (CNF, test)", ar: "8 خيوط رسم بدل 5 (CNF، تجريبي)",
        desc_en: "The game prepares its drawing on five threads, a count built into it. This gives it eight, the count CNF uses. Only on the game build the engine knows; otherwise nothing changes. The performance lab compares it.",
        desc_ar: "تجهّز اللعبة الرسم على 5 خيوط ثابتة فيها، وهذا يمنحها 8 خيوط كما في CNF. يعمل فقط على نسخة اللعبة التي يعرفها المحرك، وإلا فلا يغيّر شيئًا. ويقارنه مختبر الأداء.",
        env: &[("VICTORY_RECORD_THREADS", "8")], env_off: &[], default_on: false, risky: true },
    Patch { key: "fast_cores", en: "Game threads on the fastest cores (CNF, test)", ar: "خيوط اللعبة على أسرع الأنوية (CNF، تجريبي)",
        desc_en: "The game's threads and the engine's frame threads are bound to the processor's best cores; shader building, storage and sound stay free.",
        desc_ar: "تُربط خيوط اللعبة وخيوط الإطار في المحرك بأفضل أنوية المعالج، وتبقى خيوط بناء الشيدرز والتخزين والصوت حرة.",
        env: &[("VICTORY_CORES", "fast")], env_off: &[], default_on: false, risky: true },
    Patch { key: "compute_queue", en: "Second card queue for compute (CNF, test)", ar: "طابور ثانٍ في البطاقة للحسابات (CNF، تجريبي)",
        desc_en: "The game's plain compute work runs on a second queue of the card beside the drawing one.",
        desc_ar: "تعمل حسابات اللعبة العادية على طابور ثانٍ في البطاقة بجانب طابور الرسم.",
        env: &[("VICTORY_COMPUTE_QUEUE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "shared_allocators", en: "Reuse command lists (CNF, test)", ar: "إعادة استخدام قوائم الأوامر (CNF، تجريبي)",
        desc_en: "Command lists record on shared per-thread memory and are reset on a helper thread, and their tables keep room over a reset: less work on the sending thread.",
        desc_ar: "تُكتب قوائم الأوامر في ذاكرة مشتركة لكل خيط وتُصفَّر في خيط مساعد، وتحتفظ جداولها بمساحتها، فيقل العمل على خيط الإرسال.",
        env: &[("VICTORY_SHARED_ALLOCATORS", "1"), ("VICTORY_LIST_REUSE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "enhanced_barriers", en: "Lighter card barriers (CNF, test)", ar: "حواجز أخف في البطاقة (CNF، تجريبي)",
        desc_en: "The game's barrier groups go to the card as one enhanced-barrier call instead of many transitions. Falls back by itself when the driver lacks it.",
        desc_ar: "تُرسَل حواجز اللعبة إلى البطاقة باستدعاء واحد بدل تحويلات كثيرة. وإذا لم يدعمها التعريف عاد تلقائيًا إلى الطريقة القديمة.",
        env: &[("VICTORY_ENHANCED_BARRIERS", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "dstorage_cache", en: "Keep unpacked textures on disk (CNF, test)", ar: "حفظ الخامات المفكوكة على القرص (CNF، تجريبي)",
        desc_en: "Textures the game unpacks are saved in the cache folder (up to 32 GB) and read back on later runs instead of unpacked again. Needs free disk space.",
        desc_ar: "تُحفظ الخامات المفكوكة في مجلد الذاكرة المؤقتة (حتى 32 غيغابايت)، وتُقرأ منه في التشغيلات اللاحقة بدل فكّها من جديد. يحتاج إلى مساحة فارغة.",
        env: &[("VICTORY_DSTORAGE_CACHE", "1")], env_off: &[], default_on: false, risky: true },
    // Darner's own, off and not measured there: the same idea as ReVIctory's PRELUDE_ASIDE / SYNC_ASIDE
    // (2-4 ms a frame off the submitting thread on port-gellhorn's PC).
    Patch { key: "send_beside", en: "Copy big sends on helper threads (test)", ar: "نسخ الإرسال الكبير على خيوط مساعدة (تجريبي)",
        desc_en: "A submission's long copies go into its upload memory on helper threads while the submitting thread records the list, instead of before it. A switch of the engine's own, not measured yet.",
        desc_ar: "تجري عمليات النسخ الكبيرة لكل إرسال على خيوط مساعدة في أثناء كتابة خيط الإرسال للقائمة بدل أن تسبقها. مفتاح من المحرك نفسه لم يُقَس بعد.",
        env: &[("VICTORY_SEND_BESIDE", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "send_pass_away", en: "Changed-words pass on its own thread (test)", ar: "خطوة الكلمات المتغيّرة على خيط خاص (تجريبي)",
        desc_en: "The pass that sends changed words to the card is made and run by a thread of its own, so the submitting thread never waits for the driver to make it. A switch of the engine's own, not measured yet.",
        desc_ar: "تُبنى الخطوة التي ترسل الثوابت المتغيرة إلى البطاقة وتعمل على خيط مستقل، فلا ينتظر خيط الإرسال التعريفَ حتى يبنيها. مفتاح من المحرك نفسه لم يُقَس بعد.",
        env: &[("VICTORY_SEND_PASS_AWAY", "1")], env_off: &[], default_on: false, risky: true },
    // Every 1.5 s with the card full, Darner stops the submitting thread until the card is empty, for the
    // sweep (its own note: 107-110 ms frames instead of ~42). larp dropped that stop on 2026-12-06 (5b29228).
    Patch { key: "sweep_ahead", en: "Clean-up without stopping the card (test)", ar: "تنظيف دون إيقاف البطاقة (تجريبي)",
        desc_en: "Every second and a half, with the card's memory full, the engine waits for the card to finish everything so it can let go of idle objects; those frames were measured at 107-110 ms instead of about 42. This does the clean-up with work still in flight, as larp now does. Off by default in the engine.",
        desc_ar: "كل ثانية ونصف، عندما تمتلئ ذاكرة البطاقة، ينتظر المحرك حتى تنهي البطاقة كل عملها لينظّف ما لم يعد مستخدمًا، وقد قيست هذه الإطارات بـ107-110 مللي ثانية بدل نحو 42. يجعل هذا الخيار التنظيف يجري والعمل مستمر، كما يفعل larp الآن. مفتاح من المحرك نفسه، معطّل فيه افتراضيًا.",
        env: &[("VICTORY_SWEEP_AHEAD", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "sweep_thread", en: "Clean-up on its own thread (test)", ar: "التنظيف على خيط خاص (تجريبي)",
        desc_en: "The whole clean-up runs on a thread of its own instead of the submitting thread, with no wait for the card. Off by default in the engine.",
        desc_ar: "يجري التنظيف كله على خيط مستقل بدل خيط الإرسال، ودون انتظار البطاقة. مفتاح من المحرك نفسه، معطّل فيه افتراضيًا.",
        env: &[("VICTORY_SWEEP_OFF_THREAD", "1")], env_off: &[], default_on: false, risky: true },
    // larp turned tiered residency priorities on by default on 2026-12-07 (6308c71); Darner has the
    // top tier of the same idea behind DARNER_RESIDENCY_HIGH (host.rs `hot`), off.
    Patch { key: "residency_high", en: "Keep frame memory on the card first (test)", ar: "إبقاء ذاكرة الإطار على البطاقة أولًا (تجريبي)",
        desc_en: "When the card's memory is full, Windows moves some of it into the PC's memory. This marks render targets, depth, the card's working buffers and the like as the last to move, so plain textures go first. Aimed at hitches when the card is full (yours: 8.4 of 10.7 GB plus 5.2 GB in the PC). Off by default in the engine.",
        desc_ar: "عندما تمتلئ ذاكرة البطاقة ينقل ويندوز جزءًا منها إلى ذاكرة الجهاز. يجعل هذا الخيار أهداف الرسم والعمق ومخازن العمل في البطاقة آخر ما يُنقل، فتُنقل الخامات العادية قبلها. الهدف تقليل التعليق عند امتلاء البطاقة (لديك 8.4 من 10.7 غيغابايت، ويُضاف إليها 5.2 غيغابايت في ذاكرة الجهاز). مفتاح من المحرك نفسه، معطّل فيه افتراضيًا.",
        env: &[("VICTORY_RESIDENCY_HIGH", "1")], env_off: &[], default_on: false, risky: true },
];

/// Patches added in this update: shown with a "new" mark.
pub const NEW_PATCHES: &[&str] = &["record_threads", "fast_cores", "compute_queue", "shared_allocators", "enhanced_barriers", "dstorage_cache", "send_beside", "send_pass_away", "sweep_ahead", "sweep_thread", "residency_high"];


/// Built into our VIctory-NVIDIA build (nv-ours.patch): always on, listed for information.
#[rustfmt::skip]
pub const BUILT_IN: &[(&str, &str, &str, &str)] = &[
    ("Engine quality settings (VIctory-Hydra)", "إعدادات جودة المحرك (VIctory-Hydra)",
     "Detail distance, shadow resolution, light shafts, small far objects, car detail, trees and grass shadows: the game's own settings, changed in its code before it starts. Every place is checked byte for byte against the game's file and left alone if it differs.", "مسافة التفاصيل، ودقة الظلال، وأشعة الضوء، والعناصر الصغيرة البعيدة، وتفاصيل السيارات، والأشجار وظلال العشب: إعدادات اللعبة نفسها تُعدَّل في شفرتها قبل بدء التشغيل. يُتحقق من كل موضع بايتًا ببايت، ولا يُعدَّل شيء إذا كان ملف اللعبة مختلفًا."),
    ("DLSS black screen fix", "إصلاح الشاشة السوداء مع DLSS",
     "When the driver gives no DLSS mode for the picture size, DLAA is used instead of a black screen.", "إذا لم يوفر التعريف وضع DLSS يناسب دقة الصورة، يُستخدم DLAA بدل الشاشة السوداء."),
];


/// Every variable a patch can set: removed from the F1 file before the enabled ones are written.
/// Switches older Sunline versions wrote into the F1 file and no longer write: taken out of it.
/// The memory manager off (SLOT_EVICT/ALLOCATOR_TRIM/BUDGET_PACK=0) stopped the game at startup
/// on VIctory-NVIDIA 2026.11.29 (int3 at victory-image+0x31f50); LOAD_FIRST is gone from it.
pub const RETIRED_KEYS: &[&str] = &["VICTORY_SLOT_EVICT", "VICTORY_ALLOCATOR_TRIM", "VICTORY_BUDGET_PACK", "VICTORY_LOAD_FIRST"];

pub fn patch_keys() -> impl Iterator<Item = &'static str> {
    PATCHES.iter().flat_map(|p| p.env.iter().chain(p.env_off.iter()).map(|&(k, _)| k)).chain(DRAIN_KEYS.iter().copied())
}

/// The RAM drain's variables (Darner's ramtrim.rs `soft`, with our p16d pause drain).
pub const DRAIN_KEYS: &[&str] = &[
    "VICTORY_RAM_TRIM", "VICTORY_RAM_TRIM_FREE_MB", "VICTORY_RAM_TRIM_SET_MB", "VICTORY_RAM_TRIM_SHADER_IDLE_S",
    "VICTORY_RAM_TRIM_GRADUAL", "VICTORY_RAM_TRIM_PAUSE", "VICTORY_RAM_TRIM_WARN_MIN",
];

/// How the RAM drain works: during play (when free RAM falls under 4 GB), at the pause or the map,
/// or both.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum DrainMode {
    Play,
    Pause,
    Both,
}

/// The drain's variables. `warn_min`: minutes between low-RAM notices, `None` off.
pub fn drain_env(on: bool, mode: DrainMode, warn_min: Option<u32>, shader_min: u32) -> Vec<(&'static str, String)> {
    if !on {
        return Vec::new();
    }
    let pause = mode != DrainMode::Play;
    vec![
        ("VICTORY_RAM_TRIM", "soft".into()),
        ("VICTORY_RAM_TRIM_FREE_MB", "4096".into()),
        ("VICTORY_RAM_TRIM_SET_MB", "1048576".into()),
        ("VICTORY_RAM_TRIM_SHADER_IDLE_S", (shader_min.clamp(1, 60) * 60).to_string()),
        ("VICTORY_RAM_TRIM_GRADUAL", if mode == DrainMode::Pause { "0" } else { "1" }.into()),
        ("VICTORY_RAM_TRIM_PAUSE", if pause { "1" } else { "0" }.into()),
        ("VICTORY_RAM_TRIM_WARN_MIN", warn_min.filter(|_| pause).map_or(0, |m| m.clamp(5, 120)).to_string()),
    ]
}

/// Whether a patch is on: chosen in Sunline, else its default.
pub fn patch_on(chosen: &BTreeMap<String, bool>, key: &str) -> bool {
    chosen
        .get(key)
        .copied()
        .unwrap_or_else(|| PATCHES.iter().find(|p| p.key == key).is_some_and(|p| p.default_on))
}

/// The variables of the patches that are on.
/// The switches' variables in list order; a variable a later switch sets again takes the later value.
pub fn fixed(chosen: &BTreeMap<String, bool>) -> Vec<(&'static str, &'static str)> {
    let mut out: Vec<(&'static str, &'static str)> = Vec::new();
    for (k, v) in PATCHES
        .iter()
        .flat_map(|p| if patch_on(chosen, p.key) { p.env.iter().copied() } else { p.env_off.iter().copied() })
    {
        out.retain(|(o, _)| *o != k);
        out.push((k, v));
    }
    out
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
/// The pages of the in-game F1 menu, then ours (`ENGINE_QUALITY`).
pub const SECTIONS: &[(&str, &str)] = &[
    ("Picture", "الصورة"),
    ("Screen effects", "مؤثرات الشاشة"),
    ("Lighting", "الإضاءة"),
    ("Memory", "الذاكرة"),
    ("Frame generation", "توليد الإطارات"),
    ("Display and info", "العرض والمعلومات"),
    ("Stats panel", "لوحة الإحصائيات"),
    ("Controls", "التحكم"),
    ("Advanced (for tests)", "متقدم (للتجارب)"),
    ("Engine quality", "جودة المحرك"),
];

const ON_OFF: &[(&str, &str, &str)] = &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")];
const OFF_ON: &[(&str, &str, &str)] = &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")];

#[rustfmt::skip]
pub const GAME_ITEMS: &[GameItem] = &[
    // Graphics
    GameItem { var: "VICTORY_MENU_CONSOLE", section: 0, en: "Console", ar: "نسخة الجهاز",
        desc_en: "Which Xbox the game thinks it runs on. Series X has more detail; Series S is lighter.", desc_ar: "جهاز Xbox الذي تظن اللعبة أنها تعمل عليه: Series X بتفاصيل أكثر، وSeries S أخف.",
        values: &[("series-s", "Series S (lighter)", "Series S (أخف)"), ("series-x", "Series X (more detail)", "Series X (تفاصيل أكثر)")] },
    GameItem { var: "VICTORY_MENU_RES", section: 0, en: "Series X picture", ar: "دقة الصورة على Series X",
        desc_en: "The size the game draws at on Series X.", desc_ar: "الدقة التي ترسم بها اللعبة على Series X.",
        values: &[("1440", "2560x1440", "2560x1440"), ("1080to1440", "1080p to 1440p (lighter)", "من 1080p إلى 1440p (أخف)"), ("4k", "3840x2160 (heaviest)", "3840x2160 (الأثقل)")] },
    GameItem { var: "VICTORY_MENU_S_RES", section: 0, en: "Series S picture", ar: "دقة الصورة على Series S",
        desc_en: "The size the game draws at on Series S; the picture shown is 1920x1080. Other than 720 sets the DLSS mode.", desc_ar: "الدقة التي ترسم بها اللعبة على Series S، والصورة المعروضة 1920x1080. أي خيار غير 720 يغيّر وضع DLSS.",
        values: &[("540", "960x540 (fastest)", "960x540 (الأسرع)"), ("720", "1280x720 (the game's)", "1280x720 (دقة اللعبة)"), ("1080", "1920x1080 (DLAA)", "1920x1080 (DLAA)"), ("626", "1113x626", "1113x626")] },
    GameItem { var: "VICTORY_MENU_DLSS", section: 0, en: "DLSS", ar: "DLSS",
        desc_en: "NVIDIA's upscaler: draws smaller and rebuilds a sharp picture. Quality looks best; Performance is fastest.", desc_ar: "تقنية NVIDIA لرفع الدقة: ترسم بدقة أقل وتعيد بناء صورة حادة. الجودة أوضح، والأداء أسرع.",
        values: &[("performance", "Performance", "الأداء"), ("quality", "Quality", "الجودة"), ("balanced", "Balanced", "متوازن"), ("dlaa", "DLAA (native, heaviest)", "DLAA (بدقة كاملة، الأثقل)"), ("off", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_DLSS_PRESET", section: 0, en: "DLSS model", ar: "نموذج DLSS",
        desc_en: "Which DLSS model (preset) is used. Auto: M for Performance, L for Ultra Performance, K for the rest (the engine's tested pick).", desc_ar: "أي نموذج (Preset) يستخدمه DLSS. تلقائي: M للأداء، وL للأداء الفائق، وK للباقي (الاختيار المجرّب).",
        values: &[("auto", "Auto", "تلقائي"), ("", "Driver's choice", "اختيار التعريف"), ("k", "K", "K"), ("l", "L", "L"), ("m", "M", "M"), ("j", "J", "J")] },
    GameItem { var: "VICTORY_MENU_FRAMEGEN", section: 4, en: "Frame generation", ar: "توليد الإطارات",
        desc_en: "Adds generated frames between real ones: smoother picture, slightly more input delay. More than 2x needs an RTX 50.", desc_ar: "يضيف إطارات مولّدة بين الإطارات الحقيقية: حركة أنعم مع تأخير بسيط في الاستجابة. أكثر من 2x يحتاج RTX 50.",
        values: &[("2", "2x", "2x"), ("0", "Off", "إيقاف"), ("3", "3x", "3x"), ("4", "4x", "4x"), ("5", "5x", "5x"), ("6", "6x (most)", "6x (الأعلى)")] },
    GameItem { var: "VICTORY_MENU_FG_TYPE", section: 4, en: "Frame generation type", ar: "نوع توليد الإطارات",
        desc_en: "DLSS frame generation on RTX 40/50; AMD FSR 3 on older cards (2x only). Auto picks.", desc_ar: "توليد إطارات DLSS على RTX 40/50، وFSR 3 من AMD على البطاقات الأقدم (2x فقط). الخيار التلقائي يختار المناسب.",
        values: &[("dlss", "DLSS (RTX 40/50)", "DLSS (RTX 40/50)"), ("auto", "Auto", "تلقائي"), ("fsr", "FSR 3 (older cards)", "FSR 3 (للبطاقات الأقدم)")] },
    GameItem { var: "VICTORY_MFG_UNLOCKER", section: 4, en: "MFG Unlocker (RTX 20/30)", ar: "MFG Unlocker (RTX 20/30)",
        desc_en: "Someone else's mod (MFG Unlocker 1.7.2, comes with Sunline) for DLSS frame generation on RTX 20/30 cards. Auto: on by itself on those cards with frame generation on, and DLSS is used for it. NVIDIA does not support it and it was not tested with this game: if the picture breaks or the game stops, choose Off. Ignored on other cards.", desc_ar: "تعديل من طرف ثالث (MFG Unlocker 1.7.2، مرفق مع Sunline) يفعّل توليد إطارات DLSS على بطاقات RTX 20/30. تلقائي: يعمل تلقائيًا على هذه البطاقات إذا كان توليد الإطارات مفعّلًا ويستخدم DLSS. لا تدعمه NVIDIA ولم يُجرَّب مع هذه اللعبة: إذا فسدت الصورة أو توقفت اللعبة فاختر «إيقاف». لا تأثير له على البطاقات الأخرى.",
        values: &[("", "Auto (RTX 20/30)", "تلقائي (RTX 20/30)"), ("1", "On", "تشغيل"), ("0", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_MENU_FPS", section: 0, en: "Frame rate cap", ar: "الحد الأعلى للإطارات",
        desc_en: "The most frames a second. 30 is the game's own rate.", desc_ar: "أعلى عدد من الإطارات في الثانية، و30 هو المعدل الأصلي للعبة.",
        values: &[("120", "120", "120"), ("1000", "None", "بدون حد"), ("60", "60", "60"), ("30", "30 (the game's)", "30 (معدل اللعبة)")] },
    GameItem { var: "VICTORY_REFLEX", section: 0, en: "NVIDIA Reflex", ar: "NVIDIA Reflex",
        desc_en: "Lower input delay. Boost also keeps the card's clocks up.", desc_ar: "تأخير أقل في الاستجابة، ووضع Boost يُبقي سرعة البطاقة مرتفعة أيضًا.",
        values: &[("on", "On", "تشغيل"), ("", "Off", "إيقاف"), ("boost", "Boost", "Boost")] },
    // Display and controls
    GameItem { var: "VICTORY_FULLSCREEN", section: 5, en: "Fullscreen (no border)", ar: "ملء الشاشة (بدون إطار)",
        desc_en: "The game fills the screen in a borderless window.", desc_ar: "اللعبة تملأ الشاشة في نافذة بدون إطار.",
        values: ON_OFF },
    GameItem { var: "VICTORY_FPS_LINE", section: 5, en: "FPS at the top", ar: "عدد الإطارات أعلى الشاشة",
        desc_en: "Shows the frame rate at the top of the picture.", desc_ar: "يعرض عدد الإطارات أعلى الصورة.",
        values: &[("1", "On", "تشغيل"), ("0", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_PANEL", section: 6, en: "Stats panel (F3)", ar: "لوحة الإحصائيات (F3)",
        desc_en: "Shows the detailed stats panel from the start. F3 shows and hides it in the game.", desc_ar: "يعرض لوحة الإحصائيات المفصّلة من البداية. F3 يظهرها ويخفيها داخل اللعبة.",
        values: &[("0", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_MOUSE_CAPTURE", section: 7, en: "Mouse capture", ar: "حبس الفأرة داخل اللعبة",
        desc_en: "Keeps the mouse pointer inside the game window.", desc_ar: "يُبقي مؤشر الفأرة داخل نافذة اللعبة.",
        values: OFF_ON },
    GameItem { var: "VICTORY_IME_ENGLISH", section: 7, en: "English keyboard", ar: "لوحة مفاتيح إنجليزية",
        desc_en: "Switches the keyboard to English while the game has focus, so keys work with an Arabic layout.", desc_ar: "يحوّل لوحة المفاتيح إلى الإنجليزية داخل اللعبة كي تعمل الأزرار إذا كانت لغتك العربية.",
        values: OFF_ON },
    // Lighting
    GameItem { var: "VICTORY_AMBIENT", section: 2, en: "Light estimate", ar: "تقدير الإضاءة",
        desc_en: "Replaces the game's ray-traced indirect light with an estimate. Higher is brighter; off is darker indoors.", desc_ar: "يعوّض الإضاءة غير المباشرة (التي تحتاج إلى تتبع الأشعة) بتقدير. الرقم الأعلى أفتح، والإيقاف يجعل الأماكن المغلقة أظلم.",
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
    GameItem { var: "VICTORY_BVH_BUILDER", section: 8, en: "Old ray tracing builder (slow, broken)", ar: "باني تتبّع الأشعة القديم (بطيء وفيه أخطاء)",
        desc_en: "The game's own ray tracing. Much slower and still broken; keep off.", desc_ar: "تتبع الأشعة الخاص باللعبة. أبطأ بكثير وفيه أخطاء، فالأفضل إبقاؤه معطّلًا.",
        values: OFF_ON },
    // Engine quality (the game's own settings, patched before it starts; from VIctory-Hydra)
    GameItem { var: "VICTORY_LOD_SCALE", section: 9, en: "Detail distance (LOD)", ar: "مسافة التفاصيل (LOD)",
        desc_en: "How far buildings and objects keep their detail. Series S uses 0.50, Series X 0.75. Lower is faster; higher is sharper far away.", desc_ar: "لأي مسافة تحافظ المباني والأشياء على تفاصيلها. Series S تستخدم 0.50 وSeries X تستخدم 0.75. الأقل أسرع، والأعلى أوضح من بعيد.",
        values: &[("", "The game's", "إعداد اللعبة"), ("0.25", "0.25 (fastest)", "0.25 (الأسرع)"), ("0.35", "0.35", "0.35"), ("0.5", "0.50", "0.50"), ("0.75", "0.75", "0.75"), ("1.0", "1.00 (sharpest)", "1.00 (الأوضح)")] },
    GameItem { var: "VICTORY_LOW_SHADOWS", section: 9, en: "Shadow resolution", ar: "دقة الظلال",
        desc_en: "The size of the sun's shadow map. Lower is faster and softer.", desc_ar: "حجم خريطة ظلال الشمس. الأقل أسرع وظلاله أنعم.",
        values: &[("", "The game's", "إعداد اللعبة"), ("1024", "1024 (fastest)", "1024 (الأسرع)"), ("1280", "1280", "1280"), ("1536", "1536", "1536"), ("2048", "2048 (sharpest)", "2048 (الأوضح)")] },
    GameItem { var: "VICTORY_LOW_VOLUMETRIC", section: 9, en: "Light shafts and fog", ar: "أشعة الضوء والضباب",
        desc_en: "Low draws the volumetric light and fog at 128 px instead of 256: faster, a little blockier.", desc_ar: "المنخفض يرسم أشعة الضوء والضباب بدقة 128 بدل 256: أسرع وأخشن قليلًا.",
        values: &[("", "The game's", "إعداد اللعبة"), ("1", "Low (faster)", "منخفض (أسرع)")] },
    GameItem { var: "VICTORY_SMALL_CULL", section: 9, en: "Hide small far objects", ar: "إخفاء الأشياء الصغيرة البعيدة",
        desc_en: "Higher hides more small distant objects (1.0 is the game's). Faster, less clutter far away.", desc_ar: "القيمة الأعلى تخفي مزيدًا من العناصر الصغيرة البعيدة (1.0 إعداد اللعبة). أسرع، مع تفاصيل أقل عن بُعد.",
        values: &[("", "The game's (1.0)", "إعداد اللعبة (1.0)"), ("1.5", "1.5", "1.5"), ("2.0", "2.0", "2.0"), ("3.0", "3.0 (fastest)", "3.0 (الأسرع)")] },
    GameItem { var: "VICTORY_VEHICLE_LOD_BIAS", section: 9, en: "Car detail", ar: "تفاصيل السيارات",
        desc_en: "Higher uses simpler car models sooner.", desc_ar: "الأعلى يستخدم موديلات سيارات أبسط من مسافة أقرب.",
        values: &[("", "The game's", "إعداد اللعبة"), ("0.5", "+0.5 (simpler)", "+0.5 (أبسط)"), ("1.0", "+1.0 (simplest)", "+1.0 (الأبسط)")] },
    GameItem { var: "VICTORY_TREE_QUALITY", section: 9, en: "Tree quality", ar: "جودة الأشجار",
        desc_en: "The game's tree quality tier.", desc_ar: "مستوى جودة الأشجار في اللعبة.",
        values: &[("", "The game's", "إعداد اللعبة"), ("low", "Low", "منخفض"), ("med", "Medium", "متوسط"), ("high", "High", "عالٍ"), ("ultra", "Ultra", "ألترا")] },
    GameItem { var: "VICTORY_GRASS_SHADOWS", section: 9, en: "Grass shadows", ar: "ظلال العشب",
        desc_en: "Off: grass casts low-quality shadows. Faster in fields.", desc_ar: "إيقاف: ظلال العشب بجودة منخفضة. أسرع في الأماكن العشبية.",
        values: &[("", "The game's", "إعداد اللعبة"), ("0", "Low (faster)", "منخفض (أسرع)")] },
    GameItem { var: "VICTORY_SHADOW_EXTRAS", section: 9, en: "Glass and particle shadows", ar: "ظلال الزجاج والمؤثرات",
        desc_en: "Off: no tinted shadows through glass and no particle shadows. Faster.", desc_ar: "إيقاف: لا ظلال ملوّنة من الزجاج ولا ظلال للمؤثرات. أسرع.",
        values: &[("", "The game's", "إعداد اللعبة"), ("0", "Off (faster)", "إيقاف (أسرع)")] },
    // The rest of the in-game F1 menu (Darner's menu.rs ITEMS), each on its page.
    GameItem { var: "VICTORY_ASPECT", section: 0, en: "Aspect ratio", ar: "نسبة العرض",
        desc_en: "The shape of the picture (Series X at 1440 lines; not at 3840X2160). Pick your monitor's shape to fill it; another shape is shown with black bars. 16:9 is 2560X1440.", desc_ar: "نسبة أبعاد الصورة (Series X على 1440 سطرًا، لا مع 3840X2160). اختر نسبة شاشتك لتملأها، وأي نسبة أخرى تظهر بأشرطة سوداء. 16:9 تعني 2560X1440.",
        values: &[("", "16:9", "16:9"), ("16:10", "16:10 (2304X1440)", "16:10 (2304X1440)"), ("21:9", "21:9 (3440X1440)", "21:9 (3440X1440)"), ("32:9", "32:9 (5120X1440)", "32:9 (5120X1440)"), ("4:3", "4:3 (1920X1440)", "4:3 (1920X1440)")] },
    GameItem { var: "VICTORY_MENU_S_OUT", section: 0, en: "Picture size", ar: "حجم الصورة",
        desc_en: "The picture's size. Larger needs DLSS, next start. 3840X2160 (ultra perf) may struggle or crash on cards under 10 GB: It used 5.6 GB in a short test.", desc_ar: "حجم الصورة الناتجة. الأكبر يحتاج إلى DLSS ويُطبَّق في التشغيل التالي. قد تُثقل دقة 3840X2160 الأداء أو تسبب انهيارًا على البطاقات الأقل من 10 غيغابايت.",
        values: &[("", "1920X1080 (THE GAME)", "1920X1080 (إعداد اللعبة)"), ("1440", "2560X1440", "2560X1440"), ("4k", "3840X2160", "3840X2160")] },
    GameItem { var: "VICTORY_ADVISOR", section: 5, en: "What limits FPS (F2)", ar: "ما يحدّ الإطارات (F2)",
        desc_en: "A line at the top says what holds the frame rate back (the card, the CPU, shaders still being made) and what may help. F2 turns it on or off while you play.", desc_ar: "سطر في الأعلى يوضح ما يحدّ الإطارات (البطاقة، أو المعالج، أو شيدرز قيد البناء) وما قد يساعد. يفعّله F2 ويوقفه أثناء اللعب.",
        values: &[("0", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_MOVIE_GATE", section: 4, en: "Frame gen paused in movies", ar: "إيقاف توليد الإطارات في الفيديوهات",
        desc_en: "On: Frame generation pauses while the game plays a movie. In the world the game works on a movie nearly every frame, so on may leave frame generation off the whole time.", desc_ar: "تشغيل: يتوقف توليد الإطارات حين تعرض اللعبة فيديو. وفي العالم المفتوح تشغّل اللعبة فيديو في كل إطار تقريبًا، فقد يُعطّل هذا الخيار توليد الإطارات طوال الوقت.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_FORCE_MFG_RTX40", section: 4, en: "Force 3X on RTX 40 (mod)", ar: "إجبار 3X على RTX 40 (مود)",
        desc_en: "A mod: 3X frame generation on an RTX 40 card, which NVIDIA limits to 2X.", desc_ar: "تعديل: توليد إطارات 3X على بطاقات RTX 40 التي تحدّها NVIDIA بـ2X.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_HUD_SIDE", section: 5, en: "FPS and stats position", ar: "موضع عداد الإطارات والإحصائيات",
        desc_en: "Which corner the frame-rate line and the stats panel sit in. Pick one where they do not cover the game's own display, such as health (top left) or cash and ammo (top right).", desc_ar: "الزاوية التي يظهر فيها سطر الإطارات ولوحة الإحصائيات. اختر زاوية لا تغطي معلومات اللعبة مثل الصحة (أعلى اليسار) أو المال والذخيرة (أعلى اليمين).",
        values: &[("left", "Top left", "أعلى اليسار"), ("right", "Top right", "أعلى اليمين"), ("bottom-left", "Bottom left", "أسفل اليسار"), ("bottom-right", "Bottom right", "أسفل اليمين")] },
    GameItem { var: "VICTORY_PANEL_SEE", section: 6, en: "See-through", ar: "الشفافية",
        desc_en: "How much of the game shows through the FPS and stats. Its text stays solid. Changes at once.", desc_ar: "مقدار ما يظهر من اللعبة خلف الإطارات والإحصائيات، ويبقى النص واضحًا.",
        values: &[("", "Off (solid)", "بدون (صلبة)"), ("25", "25%", "25%"), ("50", "50%", "50%"), ("75", "75%", "75%"), ("100", "100%", "100%")] },
    GameItem { var: "VICTORY_PANEL_FPS", section: 6, en: "FPS and frame time", ar: "الإطارات وزمن الإطار",
        desc_en: "Frames a second, how long a frame takes, and the longest frame lately (a stutter shows up there).", desc_ar: "الإطارات في الثانية، وزمن الإطار، وأطول إطار مؤخرًا (يظهر التقطيع هنا).",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_GAME", section: 6, en: "Console and build", ar: "الجهاز ونسخة المحرك",
        desc_en: "Which console the game thinks it runs on (Series X or s) and which build of darner this is.", desc_ar: "الجهاز الذي تظن اللعبة أنها تعمل عليه (Series X أو S) ونسخة المحرك.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_PICTURE", section: 6, en: "Resolution, DLSS, rays", ar: "الدقة وDLSS والأشعة",
        desc_en: "The size the game draws at and the size shown, DLSS and its model, frame generation, and which ray tracing runs.", desc_ar: "الدقة التي ترسم بها اللعبة والدقة المعروضة، وDLSS ونموذجه، وتوليد الإطارات، وأي تتبع أشعة مفعّل.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_GPU", section: 6, en: "GPU time and draws", ar: "زمن البطاقة والرسم",
        desc_en: "How long the GPU works on a frame and how long the game waits for it. Draws a frame, and draws skipped. A busy GPU means the GPU limits your FPS.", desc_ar: "زمن عمل البطاقة على الإطار وزمن انتظار اللعبة لها، وعدد أوامر الرسم والمتروك منها. انشغال البطاقة يعني أنها هي ما يحدّ الإطارات.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_MEMORY", section: 6, en: "Game RAM and VRAM", ar: "ذاكرة اللعبة وذاكرة البطاقة",
        desc_en: "The RAM the game uses, and the video memory it uses out of what windows gives it, plus shared memory.", desc_ar: "الذاكرة التي تستخدمها اللعبة، وما تستخدمه من ذاكرة البطاقة مما يمنحه ويندوز، والذاكرة المشتركة.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_CPU", section: 6, en: "CPU use and free RAM", ar: "استخدام المعالج والذاكرة المتاحة",
        desc_en: "How busy the CPU is: The game and the whole PC. Free RAM on the PC and how much more can be committed.", desc_ar: "مدى انشغال المعالج: اللعبة والجهاز كله، والذاكرة المتاحة، وما يتبقى مما يستطيع ويندوز حجزه.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_SPECS", section: 6, en: "PC specs (CPU, RAM, GPU)", ar: "مواصفات الجهاز",
        desc_en: "The CPU and its clock now, the RAM and its speed, the GPU and its video memory.", desc_ar: "المعالج وسرعته الآن، والذاكرة وسرعتها، والبطاقة وذاكرتها.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_GRAPHS", section: 6, en: "Graphs", ar: "الرسوم البيانية",
        desc_en: "The last two minutes as graphs: FPS, the game CPU use, its RAM and its video memory. Bars: Submit thread time (line at 30 FPS) and what fills VRAM. Point at a part.", desc_ar: "آخر دقيقتين في رسوم بيانية: الإطارات، واستخدام اللعبة للمعالج، والذاكرة وذاكرة البطاقة.",
        values: &[("", "Shown", "ظاهر"), ("0", "Hidden", "مخفي")] },
    GameItem { var: "VICTORY_PANEL_COST", section: 6, en: "What the panel costs", ar: "تكلفة اللوحة نفسها",
        desc_en: "How many microseconds the panel itself takes a frame. For testing. Off by default.", desc_ar: "عدد الميكروثواني التي تستغرقها اللوحة نفسها في كل إطار. للتجارب.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_HDR", section: 5, en: "HDR (turn on windows HDR)", ar: "HDR (فعّل HDR في ويندوز)",
        desc_en: "On: The game renders HDR for your screen's brightness. Turn on HDR in windows first. Off: SDR, as before.", desc_ar: "تشغيل: ترسم اللعبة بنطاق HDR وفق سطوع شاشتك، ففعّل HDR في ويندوز أولًا. إيقاف: SDR كما في السابق.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_CONTROLS", section: 7, en: "Controls", ar: "التحكم",
        desc_en: "Auto: Controller prompts, keyboard ones when mouse and keyboard is on. Gamepad, DualSense: Controllers only, DualSense with PS prompts. Keyboard: Keys and mouse always.", desc_ar: "تلقائي: أزرار يد التحكم، وأزرار لوحة المفاتيح عند استخدام الفأرة ولوحة المفاتيح. يد التحكم أو DualSense: يد التحكم فقط، وDualSense بأزرار PlayStation. لوحة المفاتيح: لوحة المفاتيح والفأرة دائمًا.",
        values: &[("", "Auto", "تلقائي"), ("keyboard", "Keyboard", "لوحة المفاتيح"), ("gamepad", "Gamepad", "يد تحكم"), ("dualsense", "Dualsense (native)", "DualSense (مباشر)")] },
    GameItem { var: "VICTORY_MNK", section: 7, en: "Mouse and keyboard", ar: "الفأرة ولوحة المفاتيح",
        desc_en: "On: Play with a keyboard and mouse (the keys are in key bindings), and the game shows keyboard prompts. Off: Controllers only, with controller prompts.", desc_ar: "تشغيل: العب بلوحة المفاتيح والفأرة، وتعرض اللعبة أزرار لوحة المفاتيح. إيقاف: يد التحكم فقط.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_VEHICLE_AUTO_CENTER", section: 7, en: "Vehicle auto-center", ar: "توسيط كاميرا المركبة",
        desc_en: "On: The game swings the camera back behind a vehicle you drive. Off: The camera stays where you turned it.", desc_ar: "تشغيل: تعود الكاميرا خلف المركبة التي تقودها. إيقاف: تبقى الكاميرا حيث أدرتها.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_KEY_STICK_MENU", section: 7, en: "Map key speed", ar: "سرعة أزرار الخريطة",
        desc_en: "How far the keys push the stick in the map and menus, so WASD moves the selection slower. 1 is full speed, as the game has it. Default 0.5. On foot keys are not changed.", desc_ar: "مقدار دفع الأزرار للعصا في الخريطة والقوائم، كي يحرّك WASD الاختيار أبطأ. 1 هي السرعة الكاملة، والافتراضي 0.5. لا يتغير المشي.",
        values: &[("0.25", "0.25", "0.25"), ("0.4", "0.4", "0.4"), ("", "0.5 (DEFAULT)", "0.5 (افتراضي)"), ("0.75", "0.75", "0.75"), ("1", "1 (FULL)", "1 (كاملة)")] },
    GameItem { var: "VICTORY_SHADOW_LIFT", section: 2, en: "Gray shadow lift", ar: "رفع الظلال الرمادية",
        desc_en: "Lifts the darkest gray of shadows so they are not pitch black. 0: As the game draws them.", desc_ar: "يرفع أغمق درجات الرمادي في الظلال كي لا تكون سوداء تمامًا. 0: كما ترسمها اللعبة.",
        values: &[("0", "0% (OFF)", "0% (إيقاف)"), ("0.03", "10%", "10%"), ("0.06", "20%", "20%"), ("0.09", "30%", "30%"), ("0.12", "40%", "40%"), ("0.15", "50%", "50%"), ("0.18", "60%", "60%"), ("0.21", "70%", "70%"), ("0.24", "80%", "80%"), ("0.27", "90%", "90%"), ("0.3", "100% (MAX)", "100% (الأقصى)")] },
    GameItem { var: "VICTORY_EXPOSURE", section: 2, en: "Exposure", ar: "الإضاءة العامة (Exposure)",
        desc_en: "Makes the whole picture brighter (+) or darker (-), in camera stops. 0: As the game has it.", desc_ar: "يجعل الصورة كلها أفتح (+) أو أغمق (-). 0: كما في اللعبة.",
        values: &[("-1", "-1 EV", "-1 EV"), ("-0.5", "-0.5 EV", "-0.5 EV"), ("0", "0 (OFF)", "0 (إيقاف)"), ("0.5", "+0.5 EV", "+0.5 EV"), ("1", "+1 EV", "+1 EV")] },
    GameItem { var: "VICTORY_PROBE_NEUTRAL", section: 2, en: "Neutral probe light", ar: "إضاءة محايدة",
        desc_en: "On: Plain gray light where the light estimate has none, in place of a coloured cast. No effect with ray tracing on or light estimate off.", desc_ar: "تشغيل: ضوء رمادي محايد حيث لا تتوفر بيانات لتقدير الإضاءة، بدل لون غريب. لا أثر له مع تتبع الأشعة أو إذا كان تقدير الإضاءة معطّلًا.",
        values: &[("0.3", "On", "تشغيل"), ("0", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_MENU_RT", section: 0, en: "Ray tracing", ar: "تتبّع الأشعة",
        desc_en: "The game light, shadows and reflections. Software: On the ray tracing cores where the card has them, else in shaders. Hardware: The cores always. Off: Light estimate stands in.", desc_ar: "إضاءة اللعبة وظلالها وانعكاساتها. برمجي: على أنوية الأشعة إن وُجدت في البطاقة، وإلا فبالشيدر. عتادي: على الأنوية دائمًا. إيقاف: يحل تقدير الإضاءة محلها.",
        values: &[("off", "Off", "إيقاف"), ("software", "Software", "برمجي"), ("hardware", "Hardware", "عتادي")] },
    GameItem { var: "VICTORY_LEAVE_OUT", section: 2, en: "Face relocation and heat haze", ar: "نقل الوجوه وتموّج الحرارة",
        desc_en: "Left out: Two steps of the game are skipped, the face relocation and the heat haze. Faster, and they broke the picture on some cards. Run: The game does both.", desc_ar: "مستبعد: تُتخطى خطوتان من اللعبة، هما نقل الوجوه وتموّج الحرارة. أسرع، وكانتا تُفسدان الصورة على بعض البطاقات. تشغيل: تنفّذهما اللعبة.",
        values: &[("02384a60fda6f2d0,731a39171b568298", "Left out", "مستبعد"), ("", "Run (slower, smears)", "تشغيل (أبطأ، مع تلطيخ)")] },
    GameItem { var: "VICTORY_EARLY_DEPTH", section: 8, en: "Early depth test", ar: "اختبار العمق المبكر",
        desc_en: "On: Pixels hidden behind others are dropped before they are coloured, as on the console. Faster. Off is for tests.", desc_ar: "تشغيل: تُحذف البكسلات المخفية خلف غيرها قبل تلوينها، كما في Xbox. أسرع، والإيقاف للتجارب.",
        values: &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_WC_NO_BACK", section: 3, en: "Skip big copy-backs", ar: "تجاهل النسخ الكبيرة للخلف",
        desc_en: "On: What shaders write into big buffers stays on the card, not copied back to the PC each frame. Faster. Off only to test a missing part of the picture.", desc_ar: "تشغيل: ما تكتبه الشيدرز في المخازن الكبيرة يبقى في البطاقة ولا يُنسخ إلى الجهاز في كل إطار. أسرع. والإيقاف فقط لتجربة جزء ناقص من الصورة.",
        values: &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_INPLACE_VIEW", section: 3, en: "Card reads game memory", ar: "البطاقة تقرأ ذاكرة اللعبة مباشرة",
        desc_en: "On: The card reads parts of the game memory where they are, not a copy. Less PC memory. May be slower or not work with every card. Off: Copies, as before.", desc_ar: "تشغيل: تقرأ البطاقة أجزاء من ذاكرة اللعبة في مكانها بدل نسخها، فتقل الذاكرة المستخدمة. قد يكون أبطأ أو لا يعمل على كل البطاقات. إيقاف: النسخ كما في السابق.",
        values: &[("", "Off (copies)", "إيقاف (نسخ)"), ("1", "Part", "جزئي"), ("2", "Part and buffers", "جزئي مع المخازن")] },
    GameItem { var: "VICTORY_VRAM_BUDGET_MB", section: 3, en: "Video memory limit", ar: "حد ذاكرة البطاقة",
        desc_en: "The most video memory the game aims to use. Lower leaves room for other apps, but textures may load later. Auto: What windows says the card has.", desc_ar: "أقصى ذاكرة بطاقة تحاول اللعبة استخدامها. القيمة الأقل تترك مجالًا لبرامج أخرى، لكن الخامات قد تتأخر. تلقائي: ما يحدده ويندوز.",
        values: &[("", "Auto", "تلقائي"), ("4096", "4 GB", "4 GB"), ("6144", "6 GB", "6 GB"), ("8192", "8 GB", "8 GB"), ("10240", "10 GB", "10 GB"), ("12288", "12 GB", "12 GB")] },
    GameItem { var: "VICTORY_SOFT_VIEWS", section: 3, en: "Soft views (no cut freezes)", ar: "نسخ بدل العروض (بدون تجميد)",
        desc_en: "On: Memory the game maps twice is kept as copies, not as windows views, which froze the game at cuts.", desc_ar: "تشغيل: الذاكرة التي تربطها اللعبة مرتين تُحفظ نسخًا، لا عروضًا من ويندوز كانت تجمّد اللعبة في المشاهد السينمائية.",
        values: &[("copies", "On", "تشغيل"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_TEXTURE_NO_WAIT", section: 3, en: "Texture no wait", ar: "الخامات دون انتظار",
        desc_en: "On: A texture still loading is shown with what is there, not waited for. Fewer stalls, a blurry texture for a moment.", desc_ar: "تشغيل: تظهر الخامة التي لا تزال قيد التحميل بما توفر منها بدل الانتظار. تعليق أقل، مع خامة ضبابية لحظةً.",
        values: &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_TEXTURE_QUALITY", section: 3, en: "Texture quality", ar: "جودة الخامات",
        desc_en: "Less video memory, blurrier up close. High: Textures of 2048+ at half size. Medium: 1024+ (4096+ at a quarter). Half: All of 256+. Low: 64+, 512+ at a quarter. Restart.", desc_ar: "ذاكرة بطاقة أقل، وضبابية أكثر عن قرب. عالية: الخامات 2048 فما فوق بنصف الحجم. متوسطة: 1024 فما فوق. نصف: كل 256 فما فوق. منخفضة: الأصغر أيضًا. يتطلب إعادة التشغيل.",
        values: &[("", "Full", "كاملة"), ("high", "High (less video memory)", "عالية (ذاكرة أقل)"), ("medium", "Medium (less video memory)", "متوسطة (ذاكرة أقل)"), ("half", "Half (less still)", "نصف (أقل أيضًا)"), ("low", "Low (quarter size, least)", "منخفضة (ربع الحجم، الأقل)")] },
    GameItem { var: "VICTORY_PAINTED_EVERY", section: 2, en: "Repainted textures", ar: "الخامات المُعاد رسمها",
        desc_en: "Textures the game paints again without saying so are looked at this often. Oftener shows changes sooner, but costs time. Off: The usual checks.", desc_ar: "عدد مرات فحص الخامات التي تعيد اللعبة رسمها دون إعلام. القيمة الأكبر تُظهر التغيير أسرع لكنها تستهلك وقتًا. إيقاف: الفحص العادي.",
        values: &[("", "Off", "إيقاف"), ("1", "Every frame", "كل إطار"), ("4", "Every 4 frames", "كل 4 إطارات")] },
    GameItem { var: "VICTORY_RELAY", section: 8, en: "Relay (speed, triangles)", ar: "الإرسال عبر خيط (سرعة، مثلثات)",
        desc_en: "Sends the drawing of the game to the card from a thread of ours. Higher stages are faster, and may show broken triangles on some pcs: Lower it if they do.", desc_ar: "يرسل رسم اللعبة إلى البطاقة من خيط مستقل. المراحل الأعلى أسرع، وقد تظهر مثلثات مشوهة على بعض الأجهزة، فخفّضها إن حدث ذلك.",
        values: &[("2", "2", "2"), ("1", "1", "1"), ("0", "0 OFF", "0 إيقاف")] },
    GameItem { var: "VICTORY_CARD_STEPS", section: 8, en: "Card steps", ar: "خطوات على البطاقة",
        desc_en: "Steps that waited for the card on the CPU are done on the card in order. Higher stages are faster: Lower it if the picture breaks.", desc_ar: "خطوات كانت تنتظر البطاقة على المعالج تُنفَّذ على البطاقة بالترتيب. الأعلى أسرع، فخفّضها إذا فسدت الصورة.",
        values: &[("2", "2", "2"), ("1", "1", "1"), ("0", "0 OFF", "0 إيقاف")] },
    GameItem { var: "VICTORY_PLACED_FILLS", section: 8, en: "Constants after placed copies", ar: "الثوابت بعد النسخ المباشر",
        desc_en: "On: A fill that reads what a copy just wrote takes it from the card, not after a wait. Faster on some pcs.", desc_ar: "تشغيل: التعبئة التي تقرأ نسخة كُتبت للتو تأخذها من البطاقة دون انتظار. أسرع على بعض الأجهزة.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_NARROW_BARRIERS", section: 8, en: "Narrow GPU barriers", ar: "حواجز بطاقة ضيقة",
        desc_en: "On: The waits between GPU work cover only what is used, not everything. Can be faster. A test: Off if the picture breaks.", desc_ar: "تشغيل: يقتصر الانتظار بين مهام البطاقة على ما يُستخدم فعلًا لا على كل شيء. قد يكون أسرع. تجريبي: عطّله إذا فسدت الصورة.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_INDIRECT_BATCH", section: 8, en: "Indirect batch", ar: "تجميع الرسم غير المباشر",
        desc_en: "Draws the game has the card work out are sent in batches. Higher stages batch more: Faster. Lower it if parts of the picture go missing.", desc_ar: "تُرسَل أوامر الرسم التي تحسبها البطاقة على دفعات، والقيمة الأعلى تجمع أكثر فتكون أسرع. خفّضها إذا اختفت أجزاء من الصورة.",
        values: &[("2", "2", "2"), ("1", "1", "1"), ("0", "0 OFF", "0 إيقاف")] },
    GameItem { var: "VICTORY_CARD_BUFFERS_MIN_KB", section: 8, en: "Card compares from (KB)", ar: "البطاقة تقارن ابتداءً من (كيلوبايت)",
        desc_en: "The smallest game buffer checked for changes on the card in place of the CPU. 64 checks more of them there: Less CPU time, more card memory.", desc_ar: "أصغر مخزن في اللعبة يُفحص تغيّره على البطاقة بدل المعالج. القيمة 64 تفحص أكثر هناك: وقت معالج أقل، وذاكرة بطاقة أكثر.",
        values: &[("64", "64", "64"), ("1024", "1024", "1024")] },
    GameItem { var: "VICTORY_PORT_CONSTANTS", section: 8, en: "Constants heap in place", ar: "ذاكرة الثوابت في مكانها",
        desc_en: "The small graphics heap of the game used in place where it can be. Auto places nothing: The heap is not arranged for it without on. A test: Off if the picture breaks.", desc_ar: "تُستخدم ذاكرة الرسم الصغيرة للعبة في مكانها حيثما أمكن. الخيار التلقائي لا يغيّر شيئًا. تجريبي: عطّله إذا فسدت الصورة.",
        values: &[("", "Auto", "تلقائي"), ("0", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_THIN", section: 8, en: "Thin lists", ar: "قوائم خفيفة",
        desc_en: "On: The drawing calls of the game are recorded on our threads. Usually faster. Frame generation needs it, or async submit.", desc_ar: "تشغيل: تُسجَّل أوامر الرسم على خيوط المحرك، وهو أسرع غالبًا. يحتاجه توليد الإطارات أو الإرسال غير المتزامن.",
        values: &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_JOIN_PARTS", section: 8, en: "Join parts", ar: "دمج الأجزاء",
        desc_en: "How many parts of the game work are sent to the card as one. 8 sends fewer, bigger pieces: Less CPU time.", desc_ar: "عدد أجزاء عمل اللعبة التي تُرسل إلى البطاقة دفعة واحدة. القيمة 8 ترسل أجزاء أقل وأكبر، فيقل وقت المعالج.",
        values: &[("8", "8", "8"), ("", "1 (OFF)", "1 (إيقاف)")] },
    GameItem { var: "VICTORY_ASYNC_SUBMIT", section: 8, en: "Async submit (frame gen without thin)", ar: "إرسال غير متزامن",
        desc_en: "On: Work for the card is sent from a thread of ours, in order. Lets frame generation run with thin lists off.", desc_ar: "تشغيل: تُرسل مهام البطاقة من خيط مستقل بالترتيب، فيبقى توليد الإطارات مفعّلًا والقوائم الخفيفة معطّلة.",
        values: &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")] },
    GameItem { var: "VICTORY_NO_VIGNETTE", section: 1, en: "Vignette", ar: "تعتيم الأطراف (Vignette)",
        desc_en: "Off: The picture's vignette is left out. Shaders are translated again, once.", desc_ar: "إيقاف: يُزيل تعتيم أطراف الصورة. تُترجَم الشيدرز من جديد مرة واحدة.",
        values: &[("", "On", "تشغيل"), ("1", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_NO_AIM_VIGNETTE", section: 1, en: "Aim and speed vignette", ar: "تعتيم التصويب والسرعة",
        desc_en: "Off: None when aiming or moving fast; exposure stays too. Needs the 1.0.2.1 game executable.", desc_ar: "إيقاف: لا تعتيم في أثناء التصويب أو الحركة السريعة. يتطلب ملف اللعبة 1.0.2.1.",
        values: &[("", "On", "تشغيل"), ("1", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_NO_SCREEN_GRADIENT", section: 1, en: "Dark screen edges", ar: "أطراف الشاشة الغامقة",
        desc_en: "Off: Top, bottom and sides are not darkened. Shaders are translated again, once.", desc_ar: "إيقاف: لا تُعتَّم الحواف العلوية والسفلية والجانبية. تُترجم الشيدرز من جديد مرة واحدة.",
        values: &[("", "On", "تشغيل"), ("1", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_NO_SCREEN_OVERLAY", section: 1, en: "Screen overlay", ar: "طبقة فوق الشاشة",
        desc_en: "Off: No full-screen texture over the picture. Experiment against a dark band at the top.", desc_ar: "إيقاف: لا خامة فوق الصورة كاملة. تجريبي لعلاج شريط داكن في الأعلى.",
        values: &[("", "On", "تشغيل"), ("1", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_NO_LENS_FLARE", section: 1, en: "Lens flare", ar: "وهج العدسة",
        desc_en: "Off: No lens flare. Needs the 1.0.2.1 game executable.", desc_ar: "إيقاف: لا وهج للعدسة. يتطلب ملف اللعبة 1.0.2.1.",
        values: &[("", "On", "تشغيل"), ("1", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_NO_DOF", section: 1, en: "Depth of field", ar: "عمق المجال (DOF)",
        desc_en: "Off: No blur of what is nearer or farther than the focus.", desc_ar: "إيقاف: لا تمويه للعناصر الأقرب أو الأبعد من نقطة التركيز.",
        values: &[("", "On", "تشغيل"), ("1", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_SHARPEN", section: 0, en: "Sharpen amount", ar: "قوة الحدة",
        desc_en: "Sharpens the picture DLSS makes, before the interface is drawn. Higher is sharper. Only with DLSS on. Applies live and saves. Above 1.0 goes past the filter's own most.", desc_ar: "يزيد حدة الصورة التي يخرجها DLSS قبل رسم الواجهة، والقيمة الأعلى أحدّ. يعمل مع DLSS فقط، وما فوق 1.0 يتجاوز الحد الأقصى للمرشّح.",
        values: &[("0", "Off", "إيقاف"), ("0.05", "0.05", "0.05"), ("0.1", "0.1", "0.1"), ("0.15", "0.15", "0.15"), ("0.2", "0.2", "0.2"), ("0.25", "0.25", "0.25"), ("0.3", "0.3", "0.3"), ("0.35", "0.35", "0.35"), ("0.4", "0.4", "0.4"), ("0.45", "0.45", "0.45"), ("0.5", "0.5", "0.5"), ("0.55", "0.55", "0.55"), ("0.6", "0.6", "0.6"), ("0.65", "0.65", "0.65"), ("0.7", "0.7", "0.7"), ("0.75", "0.75", "0.75"), ("0.8", "0.8", "0.8"), ("0.85", "0.85", "0.85"), ("0.9", "0.9", "0.9"), ("0.95", "0.95", "0.95"), ("1", "1.0", "1.0"), ("1.1", "1.1", "1.1"), ("1.2", "1.2", "1.2"), ("1.3", "1.3", "1.3"), ("1.4", "1.4", "1.4"), ("1.5", "1.5", "1.5"), ("1.6", "1.6", "1.6"), ("1.7", "1.7", "1.7"), ("1.8", "1.8", "1.8"), ("1.9", "1.9", "1.9"), ("2", "2.0 (MAX)", "2.0 (الأقصى)")] },
    GameItem { var: "VICTORY_SHARPENER", section: 0, en: "Sharpener", ar: "نوع الحدة",
        desc_en: "NIS follows edges. CAS sharpens fine texture too. Amount is sharpen amount. CAS only works on a picture of 8-bit colour (the presented scene); else NIS. Live, saved.", desc_ar: "NIS يتبع الحواف، وCAS يزيد حدة التفاصيل الصغيرة أيضًا. يعمل CAS فقط على الصورة ذات الألوان 8 بت، وإلا فيُستخدم NIS.",
        values: &[("", "NIS", "NIS"), ("cas", "CAS", "CAS")] },
    GameItem { var: "VICTORY_MIP_BIAS", section: 0, en: "Texture LOD bias", ar: "دقة الخامات البعيدة (LOD BIAS)",
        desc_en: "Lower (minus) picks sharper texture detail at a distance, higher is softer. Auto (DLSS): The bias DLSS asks for its mode. Auto soft: A little less. Off: As the game has it.", desc_ar: "القيمة السالبة تختار تفاصيل خامات أحدّ عن بُعد، والموجبة أنعم. تلقائي (DLSS): ما يطلبه DLSS لوضعه. تلقائي ناعم: أقل قليلًا. إيقاف: كما في اللعبة.",
        values: &[("", "Off", "إيقاف"), ("auto", "Auto (DLSS)", "تلقائي (DLSS)"), ("auto-soft", "Auto soft", "تلقائي ناعم"), ("-3", "-3.00", "-3.00"), ("-2.75", "-2.75", "-2.75"), ("-2.5", "-2.50", "-2.50"), ("-2.25", "-2.25", "-2.25"), ("-2", "-2.00", "-2.00"), ("-1.75", "-1.75", "-1.75"), ("-1.5", "-1.50", "-1.50"), ("-1.25", "-1.25", "-1.25"), ("-1", "-1.00", "-1.00"), ("-0.75", "-0.75", "-0.75"), ("-0.5", "-0.50", "-0.50"), ("-0.25", "-0.25", "-0.25"), ("0", "0.00", "0.00"), ("0.25", "+0.25", "+0.25"), ("0.5", "+0.50", "+0.50"), ("0.75", "+0.75", "+0.75"), ("1", "+1.00", "+1.00")] },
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
        "VICTORY_ASPECT" => value(game, "VICTORY_MENU_CONSOLE") == "series-x",
        "VICTORY_MENU_S_OUT" => value(game, "VICTORY_MENU_CONSOLE") == "series-s",
        "VICTORY_MOVIE_GATE" | "VICTORY_FORCE_MFG_RTX40" => value(game, "VICTORY_MENU_FRAMEGEN") != "0",
        "VICTORY_SHARPEN" | "VICTORY_SHARPENER" => value(game, "VICTORY_MENU_DLSS") != "off",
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
pub const ENGINE_QUALITY: u8 = 9;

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

/// The Darner settings that CNF takes by its switches (not in its F10 menu), each with what it
/// becomes ([`cnf_env`]); the graphics pages show them for CNF too.
pub const CNF_FROM_DARNER: &[&str] = &[
    "VICTORY_MENU_CONSOLE",
    "VICTORY_FULLSCREEN",
    "VICTORY_HDR",
    "VICTORY_CONTROLS",
    "VICTORY_MNK",
    "VICTORY_VEHICLE_AUTO_CENTER",
    "VICTORY_PANEL",
    "VICTORY_ADVISOR",
    "VICTORY_MFG_UNLOCKER",
];

/// The Sunline settings CNF or Vodka take by their switches: Vodka's own F10 has the window
/// mode and HDR, so those two stay out of its list.
pub fn from_sunline(vodka: bool) -> Vec<&'static str> {
    CNF_FROM_DARNER.iter().copied().filter(|v| !vodka || !matches!(*v, "VICTORY_FULLSCREEN" | "VICTORY_HDR")).collect()
}

/// CNF's switches for the Darner settings it has no menu option for ([`CNF_FROM_DARNER`]).
/// Its own menu options go into its settings.ini instead, so that F10 can still change them.
pub fn cnf_env(game: &BTreeMap<String, String>, vodka: bool) -> Vec<(&'static str, String)> {
    let v = |k: &str| value(game, k).to_owned();
    let mut out: Vec<(&'static str, String)> = Vec::new();
    // Vodka has the window mode and HDR in its F10: a switch would fix them against it.
    if !vodka {
        if v("VICTORY_FULLSCREEN") == "1" {
            out.push(("LARP_DISPLAY_MODE", "borderless".into()));
        }
        out.push(("LARP_HDR", if v("VICTORY_HDR") == "1" { "1" } else { "0" }.into()));
    }
    let controls = match v("VICTORY_CONTROLS").as_str() {
        "keyboard" => "mnk",
        "gamepad" | "dualsense" => "pad",
        _ if v("VICTORY_MNK") == "1" => "mnk",
        _ => "auto",
    };
    out.push(("LARP_CONTROLS", controls.into()));
    out.push(("LARP_VEHICLE_AUTO_CENTER", if v("VICTORY_VEHICLE_AUTO_CENTER") == "0" { "0" } else { "1" }.into()));
    if v("VICTORY_PANEL") == "1" {
        out.push(("LARP_PERF_OVERLAY", "medium".into()));
    }
    if v("VICTORY_ADVISOR") == "0" {
        out.push(("LARP_NO_ADVISOR", "1".into()));
    }
    out
}

/// CNF's menu values to start from, out of the Darner picture settings (the first time CNF is
/// chosen): resolution, DLSS and its mode, frame generation, Reflex, sharpening, exposure.
pub fn cnf_seed(game: &BTreeMap<String, String>) -> Vec<(&'static str, String)> {
    let v = |k: &str| value(game, k).to_owned();
    let mut out: Vec<(&'static str, String)> = Vec::new();
    out.push(("resolution", if v("VICTORY_MENU_RES") == "4k" { "3840x2160" } else { "2560x1440" }.into()));
    let dlss = v("VICTORY_MENU_DLSS");
    if dlss == "off" {
        out.push(("upscaler", "off".into()));
    } else {
        out.push(("upscaler", "dlss".into()));
        let mode = match dlss.as_str() {
            "dlaa" => "native",
            "balanced" => "balanced",
            "performance" => "performance",
            "ultraperformance" => "ultra performance",
            _ => "quality",
        };
        out.push(("upscaler_mode", mode.into()));
        let fg = v("VICTORY_MENU_FRAMEGEN");
        if matches!(fg.as_str(), "2" | "3" | "4" | "5" | "6") {
            out.push(("frame_generation", format!("{fg}x")));
        }
    }
    out.push(("reflex", match v("VICTORY_REFLEX").as_str() { "on" => "on", "boost" => "boost", _ => "off" }.into()));
    out
}

/// What one of our patches is on CNF: built in (always on there), a switch of CNF's, or
/// nothing (`None`: Darner's only).
pub enum OnCnf {
    BuiltIn,
    Switch(&'static [(&'static str, &'static str)]),
}

/// How one of our fixes stands on an engine (the fixes page).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Switch,
    BuiltIn,
    No,
}

/// Darner takes every fix as a switch; CNF and Vodka as [`on_cnf`] says, but Vodka has no
/// intro skipping of CNF's.
pub fn on_engine(darner: bool, vodka: bool, patch: &str) -> Support {
    if darner {
        return Support::Switch;
    }
    if vodka && patch == "skip_intro" {
        return Support::No;
    }
    match on_cnf(patch) {
        Some(OnCnf::BuiltIn) => Support::BuiltIn,
        Some(OnCnf::Switch(_)) => Support::Switch,
        None => Support::No,
    }
}

pub fn on_cnf(patch: &str) -> Option<OnCnf> {
    match patch {
        "skip_intro" => Some(OnCnf::Switch(&[("LARP_SKIP_BINK", "1"), ("LARP_SKIP_INTRO", "1")])),
        "residency_high" => Some(OnCnf::BuiltIn),
        "record_threads" | "compute_queue" | "shared_allocators" | "dstorage_cache" | "enhanced_barriers" => Some(OnCnf::BuiltIn),
        _ => None,
    }
}

/// CNF's switches for the patches that are switches there ([`on_cnf`]), on as chosen.
pub fn cnf_patches(chosen: &BTreeMap<String, bool>) -> Vec<(&'static str, &'static str)> {
    PATCHES
        .iter()
        .filter(|p| patch_on(chosen, p.key))
        .filter_map(|p| match on_cnf(p.key) {
            Some(OnCnf::Switch(env)) => Some(env.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The RAM drain's variables under CNF's names (our port of Darner's drain, `LARP_RAM_TRIM*`).
pub fn cnf_drain_env(on: bool, mode: DrainMode, warn_min: Option<u32>, shader_min: u32) -> Vec<(String, String)> {
    drain_env(on, mode, warn_min, shader_min)
        .into_iter()
        .map(|(k, v)| (k.replacen("VICTORY_", "LARP_", 1), v))
        .collect()
}

/// `series-s` or `series-x`, for CNF's `--console`.
pub fn cnf_console(game: &BTreeMap<String, String>) -> &'static str {
    if value(game, "VICTORY_MENU_CONSOLE") == "series-s" { "series-s" } else { "series-x" }
}

#[cfg(test)]
mod cnf_tests {
    use super::*;
    #[test]
    fn darner_settings_become_cnf_ones() {
        let mut game = BTreeMap::new();
        game.insert("VICTORY_MENU_DLSS".to_owned(), "balanced".to_owned());
        game.insert("VICTORY_MENU_FRAMEGEN".to_owned(), "2".to_owned());
        game.insert("VICTORY_REFLEX".to_owned(), "on".to_owned());
        game.insert("VICTORY_CONTROLS".to_owned(), "keyboard".to_owned());
        let seed = cnf_seed(&game);
        let get = |k: &str| seed.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("upscaler"), Some("dlss"));
        assert_eq!(get("upscaler_mode"), Some("balanced"));
        assert_eq!(get("frame_generation"), Some("2x"));
        assert_eq!(get("reflex"), Some("on"));
        assert_eq!(get("resolution"), Some("2560x1440"));
        let env = cnf_env(&game, false);
        assert!(env.contains(&("LARP_CONTROLS", "mnk".to_owned())));
        game.insert("VICTORY_MENU_CONSOLE".to_owned(), "series-x".to_owned());
        assert_eq!(cnf_console(&game), "series-x");
    }
}

#[cfg(test)]
mod drain_tests {
    use super::*;
    fn get(v: &[(&str, String)], k: &str) -> String {
        v.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()).unwrap_or_default()
    }
    #[test]
    fn the_drain_follows_its_choices() {
        assert!(drain_env(false, DrainMode::Both, Some(30), 10).is_empty());
        let both = drain_env(true, DrainMode::Both, Some(30), 10);
        assert_eq!(get(&both, "VICTORY_RAM_TRIM_PAUSE"), "1");
        assert_eq!(get(&both, "VICTORY_RAM_TRIM_GRADUAL"), "1");
        assert_eq!(get(&both, "VICTORY_RAM_TRIM_WARN_MIN"), "30");
        assert_eq!(get(&both, "VICTORY_RAM_TRIM_SHADER_IDLE_S"), "600");
        let pause = drain_env(true, DrainMode::Pause, Some(500), 10);
        assert_eq!(get(&pause, "VICTORY_RAM_TRIM_GRADUAL"), "0");
        assert_eq!(get(&pause, "VICTORY_RAM_TRIM_WARN_MIN"), "120");
        assert_eq!(get(&drain_env(true, DrainMode::Both, Some(1), 10), "VICTORY_RAM_TRIM_WARN_MIN"), "5");
        let play = drain_env(true, DrainMode::Play, Some(30), 10);
        assert_eq!(get(&play, "VICTORY_RAM_TRIM_PAUSE"), "0");
        assert_eq!(get(&play, "VICTORY_RAM_TRIM_WARN_MIN"), "0");
        assert_eq!(get(&drain_env(true, DrainMode::Both, None, 10), "VICTORY_RAM_TRIM_WARN_MIN"), "0");
        assert!(drain_env(true, DrainMode::Both, None, 10).iter().all(|(k, _)| DRAIN_KEYS.contains(k)));
    }
}
