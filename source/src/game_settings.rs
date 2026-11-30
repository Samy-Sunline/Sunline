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
    Patch { key: "ready", en: "Build shaders before the game starts", ar: "بناء الشيدرات قبل بدء اللعبة",
        desc_en: "Builds the shaders of places you already visited before the game opens, so they show at once instead of popping in. Quick after the first time.",
        desc_ar: "يبني شيدرات الأماكن اللي زرتها قبل ما تفتح اللعبة، فتظهر مباشرة بدل ما تتأخر. سريع بعد أول مرة.",
        env: &[], env_off: &[], default_on: true, risky: false },
    Patch { key: "card_buffers", en: "Game buffers in graphics card memory (2 GB)", ar: "ذاكرة مؤقتة للعبة داخل ذاكرة الكرت (2 جيجا)",
        desc_en: "Keeps copies of the game's buffers in the card's own memory. Copying data back went from 22 to 13 ms a frame.",
        desc_ar: "يحفظ نسخ من بيانات اللعبة في ذاكرة كرت الشاشة نفسها. وقت نسخ البيانات نزل من 22 إلى 13 ملي ثانية لكل فريم.",
        env: &[("VICTORY_CARD_BUFFERS_MB", "2048")], env_off: &[], default_on: true, risky: false },
    Patch { key: "workers", en: "14 shader build workers", ar: "14 عامل لبناء الشيدرات",
        desc_en: "Uses more processor threads to build shaders, so a new or cleared cache fills faster.",
        desc_ar: "يستخدم أنوية أكثر من المعالج لبناء الشيدرات، فيتجهّز الكاش الجديد أسرع.",
        env: &[("VICTORY_PIPELINE_WORKERS", "14")], env_off: &[], default_on: true, risky: false },
    Patch { key: "skip_water", en: "Fix dark squares on the sea", ar: "إصلاح المربعات الغامقة على البحر",
        desc_en: "Leaves out two water shaders that draw dark squares behind boats on NVIDIA cards. The wake behind boats may look simpler.",
        desc_ar: "يتخطّى شيدرين للماء يرسمون مربعات غامقة ورا القوارب على كروت NVIDIA. ممكن أثر الموج ورا القارب يصير أبسط.",
        env: &[("VICTORY_SKIP_PIPELINES", "5dc3b25986622949,6f225b641c5b0708")], env_off: &[], default_on: true, risky: false },
    Patch { key: "bvh_miss", en: "Fix purple plants", ar: "إصلاح النباتات البنفسجية",
        desc_en: "Without the game's ray tracing, light rays read leftover memory and plants turned purple or magenta outdoors on NVIDIA. Rays now miss at once.",
        desc_ar: "بدون تتبّع الأشعة حق اللعبة، كانت أشعة الإضاءة تقرأ بيانات قديمة من الذاكرة فتطلع النباتات بنفسجية برّا على كروت NVIDIA. الحين الأشعة تتجاهلها مباشرة.",
        env: &[("VICTORY_BVH_MISS", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "sweep_15s", en: "Clean card memory every 15 s (new)", ar: "تنظيف ذاكرة الكرت كل 15 ثانية (جديد)",
        desc_en: "The memory sweep paused a frame every 1.5 s (a small regular stutter). Now every 15 s, back to 1.5 s when memory runs short. Off: every 1.5 s, as before.",
        desc_ar: "تنظيف الذاكرة كان يوقف فريم كل ثانية ونص (تقطيع خفيف ومتكرر). الحين كل 15 ثانية، ويرجع كل ثانية ونص إذا ضاقت الذاكرة. إيقاف: كل ثانية ونص زي قبل.",
        env: &[], env_off: &[("VICTORY_SWEEP_EVERY_MS", "1500")], default_on: true, risky: false },
    Patch { key: "dstorage_low", en: "Game data unpacked at lower priority (new)", ar: "فك بيانات اللعبة بأولوية أقل (جديد)",
        desc_en: "The threads that unpack streamed data give way to the drawing threads: fewer big stutters (361 to 98 ms on an RTX 4070 Ti). Textures may arrive a moment later.",
        desc_ar: "خيوط فك ضغط البيانات تعطي الأولوية لخيوط الرسم: تقطيع كبير أقل (من 361 إلى 98 ملي ثانية على 4070 Ti). ممكن التكسترات تتأخر لحظة.",
        env: &[], env_off: &[("VICTORY_DSTORAGE_PRIORITY", "0")], default_on: true, risky: false },
    Patch { key: "library_save_late", en: "Save the shader file less often while playing (new)", ar: "حفظ ملف الشيدرات أقل وقت اللعب (جديد)",
        desc_en: "The shader file (over 1 GB) was saved every 20 s while new places loaded, a stutter. Now at most every 3 minutes, when the game is quiet, and on exit. After a crash the last minutes are built again.",
        desc_ar: "ملف الشيدرات (أكثر من جيجا) كان ينحفظ كل 20 ثانية وقت دخول أماكن جديدة، ويسبب تقطيع. الحين كل 3 دقايق كحد أقصى، ولما يهدى اللعب، وعند الإغلاق. إذا كرشت اللعبة تنبني شيدرات آخر الدقايق من جديد.",
        env: &[], env_off: &[("VICTORY_LIBRARY_SAVE_BUSY_S", "20")], default_on: true, risky: false },
    Patch { key: "steady_vram", en: "Steady card memory budget (new)", ar: "تثبيت مساحة ذاكرة الكرت (جديد)",
        desc_en: "Windows moved the card memory the game may use up and down 2,924 times in one 16-minute session (up to 19 a second, while other programs used the card), and every move changed which textures were made or let go: stutter. Now the lowest budget given is kept.",
        desc_ar: "ويندوز كان يغيّر مساحة ذاكرة الكرت المسموحة للعبة 2,924 مرة في جلسة 16 دقيقة (لين 19 مرة بالثانية، لما برامج ثانية تستخدم الكرت)، وكل تغيير يغيّر التكسترات اللي تنبني أو تنشال، ويسبب تهنيق. الحين تثبت على أقل مساحة أعطاها.",
        env: &[("VICTORY_VRAM_BUDGET_MB", "auto")], env_off: &[], default_on: true, risky: false },
    Patch { key: "nested_split", en: "Split long copies over the threads (new)", ar: "تقسيم النسخ الطويلة على الخيوط (جديد)",
        desc_en: "Before each batch goes to the card, game memory is copied on helper threads. A long piece met there ran on one thread while the others waited (8.7 ms a frame typically, up to 37 ms, measured here). Now its parts go to whichever thread is free.",
        desc_ar: "قبل ما تروح كل دفعة للكرت، تنتسخ ذاكرة اللعبة على خيوط مساعدة. القطعة الطويلة هناك كانت تشتغل على خيط واحد والباقي ينتظرون (8.7 مللي ثانية كل فريم عادةً، ولين 37، حسب القياس عندنا). الحين أجزاءها تروح لأي خيط فاضي.",
        env: &[("VICTORY_NESTED_SPLIT", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "wide_threads", en: "12 threads for memory and texture refreshes (test)", ar: "12 خيط لتحديث الذاكرة والتكسترات (تجربة)",
        desc_en: "Before each batch goes to the card, some 1,100 copies of game memory and 350 textures are brought up to date on helper threads while the game waits: 17.6 ms a frame in heavy places. The engine keeps 6 threads for it on a 16-thread processor; this gives it 12.",
        desc_ar: "قبل ما تروح كل دفعة للكرت، يتحدث حوالي 1,100 جزء من ذاكرة اللعبة و350 تكستر على خيوط مساعدة واللعبة تنتظر: 17.6 مللي ثانية كل فريم في الأماكن الثقيلة. المحرك يخصص لها 6 خيوط على معالج فيه 16، وهذا يعطيها 12.",
        env: &[("VICTORY_WIDE_THREADS", "12")], env_off: &[], default_on: false, risky: false },
    Patch { key: "refresh_probe", en: "Measure the refreshes (diagnostics)", ar: "قياس التحديثات (تشخيص)",
        desc_en: "Writes once a second to the log where the time of the refreshes of game memory goes: telling unchanged ones, asking the write watch, copying. Changes nothing in the game.",
        desc_ar: "يكتب في السجل كل ثانية وين يروح وقت تحديثات ذاكرة اللعبة: فحص اللي ما تغير، وسؤال مراقب الكتابة، والنسخ. ما يغيّر شي في اللعبة.",
        env: &[("VICTORY_REFRESH_PROBE", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "new_batch", en: "Check unchanged refreshes in one pass (test)", ar: "فحص التحديثات اللي ما تغيرت بمرة وحدة (تجربة)",
        desc_en: "Every frame some 8,700 copies of game memory are checked, about 85% unchanged, and each check locked and read the engine's list of written pages again. With this the list is read once for all the copies of a flush, the way emulators check their dirty pages in bulk. The engine's own switch (VICTORY_NEW_BATCH), off in it by default.",
        desc_ar: "كل فريم ينفحص حوالي 8,700 نسخة من ذاكرة اللعبة، وحوالي 85% منها ما تغيرت. وكل فحص كان يقفل ويقرا قائمة الصفحات المكتوبة في المحرك من جديد. مع هذا الخيار القائمة تنقرا مرة وحدة لكل النسخ، بنفس الطريقة اللي تفحص فيها المحاكيات صفحاتها المتغيرة دفعة وحدة. هذا مفتاح من المحرك نفسه (VICTORY_NEW_BATCH)، ومطفّى فيه افتراضياً.",
        env: &[("VICTORY_NEW_BATCH", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "flush_sift", en: "Sort out unchanged refreshes on all cores (test)", ar: "فرز التحديثات اللي ما تغيرت على كل الأنوية (تجربة)",
        desc_en: "Every frame the engine brings some 8,700 copies of game memory up to date, and about 85% of them have not changed. With this, the unchanged ones are found on all CPU cores at once before any work is done, instead of one by one. The engine's own switch (VICTORY_FLUSH_SIFT), off in it by default.",
        desc_ar: "كل فريم المحرك يحدّث حوالي 8,700 نسخة من ذاكرة اللعبة، وحوالي 85% منها ما تغيرت. مع هذا الخيار، يفرز اللي ما تغير على كل أنوية المعالج مرة وحدة قبل أي شغل، بدل ما يمر عليها وحدة وحدة. هذا مفتاح من المحرك نفسه (VICTORY_FLUSH_SIFT)، ومطفّى فيه افتراضياً.",
        env: &[("VICTORY_FLUSH_SIFT", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "gray_stand_in", en: "Gray stand-in for late textures (8 GB cards)", ar: "تكستر رمادي بدل التكستر المتأخر (كروت 8 جيجا)",
        desc_en: "A texture not loaded yet is drawn gray instead of black or green. For 8 GB cards. On larger cards it draws smoke and particles as gray triangles and some objects flat, so it is off.",
        desc_ar: "التكستر اللي ما تحمّل بعد ينرسم رمادي بدل أسود أو أخضر. مخصص لكروت 8 جيجا. على الكروت الأكبر يخلّي الدخان والمؤثرات مثلثات رمادية وبعض المجسمات مسطّحة، عشان كذا مطفي.",
        env: &[("VICTORY_NEUTRAL_VIEWS", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "no_wait_resident", en: "Don't wait for new memory (test)", ar: "عدم انتظار الذاكرة الجديدة (تجربة)",
        desc_en: "Experimental: may reduce stutter when entering a new scene. VIctory-NVIDIA's notes report one device-lost crash with it.",
        desc_ar: "تجريبي: ممكن يقلّل التقطيع لما تدخل مشهد جديد. ملاحظات VIctory-NVIDIA تذكر إنه سبّب كراش (device lost) مرة.",
        env: &[("VICTORY_WAIT_RESIDENT", "0")], env_off: &[], default_on: false, risky: true },
    Patch { key: "bench_set", en: "Engine's 2026-11-30 speed set (new)", ar: "حزمة السرعة الجديدة من المحرك (جديد)",
        desc_en: "The set the engine's author measured on 2026-11-30: work kept on the card, fewer waits, lazier compares. 15.7 fps to 17.4-18.4 there, dips 12.7-15.7 instead of 8.8-10.",
        desc_ar: "الحزمة اللي قاسها صاحب المحرك يوم 30-11: شغل أكثر يبقى على الكرت، انتظار أقل، ومقارنات أخف. عنده الفريمات من 15.7 إلى 17.4-18.4، والهبوطات صارت 12.7-15.7 بدل 8.8-10.",
        env: &[("VICTORY_CARD_ALL", "1"), ("VICTORY_UAV_FOLD", "1"), ("VICTORY_WAIT_SHARE", "1"), ("VICTORY_QUIET_WAITS", "1"),
               ("VICTORY_TEXTURE_SOFT_MB", "3000"), ("VICTORY_LAZY_COMPARE_MB", "64"), ("VICTORY_LAZY_NARROW", "1"),
               ("VICTORY_TABLE_SAME", "1"), ("VICTORY_CARD_CPU_FILE", "1")], env_off: &[], default_on: true, risky: false },
    Patch { key: "map_once", en: "Map streamed memory in one go (test)", ar: "ربط ذاكرة العالم دفعة وحدة (تجربة)",
        desc_en: "Takes the locks once per mapping call instead of once per range. The author measured the worst frame while the world streams at 170-210 ms instead of 300-555. Off in the engine by default.",
        desc_ar: "يقفل الذاكرة مرة وحدة لكل عملية ربط بدل كل جزء. صاحب المحرك قاس أسوأ فريم وقت تحميل العالم 170-210 ملي ثانية بدل 300-555. مطفي افتراضيًا في المحرك.",
        env: &[("VICTORY_MAP_ONCE", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "nan_scrub", en: "Clean broken colour values", ar: "تنظيف قيم الألوان الخربانة",
        desc_en: "Broken numbers (NaN) a shader makes are cleaned before they spread into black or white specks. Turning it off rebuilds the shaders once.",
        desc_ar: "القيم الخربانة (NaN) اللي تطلع من الشيدرات تتنظف قبل ما تنتشر وتصير نقط سودا أو بيضا. إطفاؤه يعيد بناء الشيدرات مرة وحدة.",
        env: &[], env_off: &[("VICTORY_NAN_SCRUB", "0")], default_on: true, risky: false },
    Patch { key: "copy_back_classes", en: "Leave shader writes on the card by memory class (test)", ar: "إبقاء كتابات الشيدر على الكرت حسب نوع الذاكرة (تجربة)",
        desc_en: "Like Whiplash's GPU_RESIDENT: writes the game never reads stay on the card (copy-back 12.9 to 10 ms, about +1 fps). The engine took it out of its defaults: faces and hair were pulled to a point.",
        desc_ar: "زي GPU_RESIDENT حق Whiplash: الكتابات اللي اللعبة ما تقراها تبقى على الكرت (النسخ من 12.9 إلى 10 ملي ثانية، تقريبًا +1 فريم). المحرك شاله من الافتراضي لأنه خرّب الوجوه والشعر.",
        env: &[("VICTORY_UNIFIED_BACK", "wc,coherent,cpu-only,unknown"), ("VICTORY_WC_PIECES", "2"), ("VICTORY_WC_NO_BACK_PC", "1"), ("VICTORY_WC_NO_BACK_MIN_BYTES", "1024")],
        env_off: &[], default_on: false, risky: true },
    Patch { key: "hw_rt", en: "Real ray tracing on the card (experimental)", ar: "تتبع أشعة حقيقي بالكرت (تجريبي)",
        desc_en: "The game's ray tracing on the card's own RT cores (DXR) instead of the light estimate. New and experimental: slower, may flicker.",
        desc_ar: "تتبع الأشعة حق اللعبة على أنوية RT في الكرت (DXR) بدل الإضاءة التقديرية. جديد وتجريبي: أبطأ وممكن يرمش.",
        env: &[("VICTORY_HW_RT", "1")], env_off: &[], default_on: false, risky: true },
    Patch { key: "cut_tables", en: "Remake tables after cut lists (Whiplash, test)", ar: "إعادة بناء الجداول بعد القوائم المقطوعة (Whiplash، تجربة)",
        desc_en: "From Whiplash: after a list is cut at a wait, its descriptor tables are made again. For wrong textures after cuts; costs some processor time.",
        desc_ar: "من Whiplash: بعد ما تنقطع قائمة الرسم عند انتظار، تنبني جداولها من جديد. لتكسترات غلط بعد القطع؛ ياخذ شوي من وقت المعالج.",
        env: &[("VICTORY_CUT_TABLES", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "list_alias_exact", en: "Exact shared-texture reads (Whiplash, test)", ar: "قراءة دقيقة للتكسترات المشتركة (Whiplash، تجربة)",
        desc_en: "From Whiplash: a texture shown through another texture's memory is read fresh each time, not taken as ready. For stale lighting or sky; costs some processor time.",
        desc_ar: "من Whiplash: التكستر اللي ينعرض من ذاكرة تكستر ثاني ينقرى جديد كل مرة بدل ما ينحسب جاهز. لإضاءة أو سماء قديمة؛ ياخذ شوي من وقت المعالج.",
        env: &[("VICTORY_LIST_ALIAS_EXACT", "1")], env_off: &[], default_on: false, risky: false },
    Patch { key: "spare_scale", en: "Spare card blocks by budget (test)", ar: "الذاكرة الاحتياطية حسب المساحة (تجربة)",
        desc_en: "Like Whiplash's SPARES_BY_HEADROOM: fewer empty texture blocks are kept when the card's budget is tight.",
        desc_ar: "زي SPARES_BY_HEADROOM حق Whiplash: يخلي كمية أقل من الذاكرة الفاضية محجوزة لما تضيق مساحة الكرت.",
        env: &[("VICTORY_SPARE_SCALE", "1")], env_off: &[], default_on: false, risky: false },
];

/// Built into our VIctory-NVIDIA build (nv-ours.patch): always on, listed for information.
#[rustfmt::skip]
pub const BUILT_IN: &[(&str, &str, &str, &str)] = &[
    ("Shader progress in the window title", "عدّاد الشيدرات في عنوان النافذة",
     "The game window's title shows how many shaders are still being built.", "عنوان نافذة اللعبة يبيّن كم شيدر باقي ينبني."),
    ("DLSS black screen fix", "إصلاح الشاشة السوداء مع DLSS",
     "When the driver gives no DLSS mode for the picture size, DLAA is used instead of a black screen.", "إذا التعريف ما أعطى وضع DLSS يناسب دقة الصورة، يستخدم DLAA بدل الشاشة السوداء."),
    ("Water fix in release builds", "تفعيل إصلاح الماء في النسخة العادية",
     "Makes the shader skip list work outside diagnostic builds.", "يخلّي قائمة الشيدرات المتخطّاة تشتغل في النسخة العادية مو بس نسخة التشخيص."),
    ("Green and black textures on 8 GB cards", "إصلاح التكسترات الخضراء والسوداء على كروت 8 جيجا",
     "Memory for render targets is kept aside properly (the gray stand-in is a switch in the patches).", "ذاكرة الكرت تنحجز صح للرسم (التكستر الرمادي البديل صار مفتاح في الإصلاحات)."),
    ("White grain on floors", "إصلاح النقاط البيضاء على الأرضيات",
     "Reflection rays that found nothing no longer take the sky's light (white grain on shiny floors).", "أشعة الانعكاس اللي ما لقت شي ما تاخذ ضوء السماء (كانت تطلع نقاط بيضاء على الأرضيات اللامعة)."),
    ("DLSS sizes kept", "حفظ مقاسات DLSS",
     "DLSS's best sizes are worked out once and kept, and a render that fits no mode gets the nearest one.", "مقاسات DLSS المناسبة تنحسب مرة وحدة وتنحفظ، والصورة اللي ما يناسبها أي وضع تاخذ أقرب واحد."),
    ("Ultrawide and high-DPI screens", "دعم الشاشات العريضة وعالية الدقة",
     "Fullscreen keeps the picture's shape on ultrawide monitors (bars at the sides) and uses the real pixels on scaled 4K screens.", "ملء الشاشة يحافظ على أبعاد الصورة في الشاشات العريضة (أشرطة على الجوانب)، ويستخدم الدقة الحقيقية في شاشات 4K المكبّرة."),
    ("Launcher script fix", "إصلاح سكربت التشغيل",
     "The launch script keeps going when VIctory writes its normal messages (they stopped it before).", "سكربت التشغيل يكمل لما VIctory يكتب رسايله العادية (كانت توقّفه قبل)."),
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
    ("Engine switches (advanced)", "مفاتيح المحرك (متقدمة)"),
];

const ON_OFF: &[(&str, &str, &str)] = &[("1", "On", "تشغيل"), ("", "Off", "إيقاف")];
const OFF_ON: &[(&str, &str, &str)] = &[("", "Off", "إيقاف"), ("1", "On", "تشغيل")];
const STAGES: &[(&str, &str, &str)] = &[("2", "2", "2"), ("1", "1", "1"), ("0", "0 (off)", "0 (إيقاف)")];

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
        desc_en: "Which DLSS model (preset) is used. L worked best here; Driver's choice lets the driver choose.", desc_ar: "أي نموذج (Preset) يستخدمه DLSS. نموذج L هو اللي اشتغل أفضل عندنا، و«اختيار التعريف» يخلّي التعريف يختار.",
        values: &[("l", "L", "L"), ("", "Driver's choice", "اختيار التعريف"), ("k", "K", "K"), ("j", "J", "J"), ("m", "M", "M")] },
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
        values: &[("1.5", "1.5", "1.5"), ("1", "1", "1"), ("2", "2", "2"), ("", "None", "بدون حد")] },
    GameItem { var: "VICTORY_WATER_LIGHT", section: 2, en: "Water light", ar: "إضاءة الماء",
        desc_en: "Lights the water surface correctly.", desc_ar: "يضيء سطح الماء بشكل صحيح.",
        values: &[("", "On", "تشغيل"), ("0", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_BVH_BUILDER", section: 2, en: "Ray tracing (slow, broken)", ar: "تتبّع الأشعة (بطيء وفيه أخطاء)",
        desc_en: "The game's own ray tracing. Much slower and still broken; keep off.", desc_ar: "تتبّع الأشعة حق اللعبة. أبطأ بكثير وفيه أخطاء، خلّه مطفّى.",
        values: OFF_ON },
    // Engine switches (advanced)
    GameItem { var: "VICTORY_LEAVE_OUT", section: 3, en: "Heat haze and decal defrag", ar: "تموّج الحرارة وترتيب الملصقات",
        desc_en: "Left out: the heat-haze pass (smeared blocks) and the decal heap's defrag (5.6 ms a frame).", desc_ar: "متخطّى: تأثير تموّج الحرارة (يطلع بقع ملطّخة) وترتيب ذاكرة الملصقات (5.6 ملي ثانية لكل فريم).",
        values: &[("02384a60fda6f2d0,731a39171b568298", "Left out", "متخطّى"), ("", "Run (slower, smears)", "تشغيل (أبطأ، فيه تلطيخ)")] },
    GameItem { var: "VICTORY_EARLY_DEPTH", section: 3, en: "Early depth test", ar: "اختبار العمق المبكر",
        desc_en: "Skips hidden pixels before shading them, as the console does. Faster.", desc_ar: "يتخطّى البكسلات المخفية قبل تلوينها زي ما يسوي الجهاز. أسرع.",
        values: ON_OFF },
    GameItem { var: "VICTORY_WC_NO_BACK", section: 3, en: "Skip big copy-backs", ar: "تخطّي النسخ الكبيرة للمعالج",
        desc_en: "Big shader writes stay on the card instead of being copied back (about 5 ms a frame faster).", desc_ar: "الكتابات الكبيرة من الشيدرات تبقى على الكرت بدل ما تنسخ للمعالج (أسرع بحوالي 5 ملي ثانية لكل فريم).",
        values: ON_OFF },
    GameItem { var: "VICTORY_SOFT_VIEWS", section: 3, en: "Soft views (no cut freezes)", ar: "عرض مرن (بدون تجمّد بين اللقطات)",
        desc_en: "Avoids short freezes at cutscene cuts.", desc_ar: "يمنع التجمّد القصير عند تغيّر اللقطات في المشاهد السينمائية.",
        values: &[("copies", "On", "تشغيل"), ("", "Off", "إيقاف")] },
    GameItem { var: "VICTORY_TEXTURE_NO_WAIT", section: 3, en: "Texture no wait", ar: "عدم انتظار التكسترات",
        desc_en: "Draws on while textures load instead of waiting (less stutter, textures may sharpen a moment later).", desc_ar: "يكمل الرسم وقت تحميل التكسترات بدل الانتظار (تقطيع أقل، وممكن التكستر يتوضّح بعد لحظة).",
        values: ON_OFF },
    GameItem { var: "VICTORY_RELAY", section: 3, en: "Relay (speed; may show triangles)", ar: "التمرير (سرعة؛ ممكن تطلع مثلثات)",
        desc_en: "Passes the game's draw lists on in stages. 2 is fastest; lower it if stray triangles appear.", desc_ar: "يمرّر أوامر الرسم على مراحل. 2 الأسرع، نزّله إذا طلعت مثلثات غريبة.",
        values: STAGES },
    GameItem { var: "VICTORY_CARD_STEPS", section: 3, en: "Card steps", ar: "خطوات على الكرت",
        desc_en: "Moves planning work onto the graphics card. 2 is fastest.", desc_ar: "ينقل بعض شغل التخطيط لكرت الشاشة. 2 الأسرع.",
        values: STAGES },
    GameItem { var: "VICTORY_INDIRECT_BATCH", section: 3, en: "Indirect batch", ar: "تجميع الأوامر غير المباشرة",
        desc_en: "Groups the game's indirect draws together. 2 is fastest.", desc_ar: "يجمّع أوامر الرسم غير المباشرة مع بعض. 2 الأسرع.",
        values: STAGES },
    GameItem { var: "VICTORY_CARD_BUFFERS_MIN_KB", section: 3, en: "Card compares from (KB)", ar: "المقارنة على الكرت من (كيلوبايت)",
        desc_en: "The smallest buffer compared on the graphics card instead of the processor.", desc_ar: "أصغر حجم بيانات يتقارن على كرت الشاشة بدل المعالج.",
        values: &[("64", "64", "64"), ("1024", "1024", "1024")] },
    GameItem { var: "VICTORY_PORT_CONSTANTS", section: 3, en: "Constants heap in place", ar: "قراءة الثوابت من مكانها",
        desc_en: "The card reads the game's constants in place. Slower here (9.8 fps against 13.4); keep off.", desc_ar: "الكرت يقرأ ثوابت اللعبة من مكانها في الذاكرة. أبطأ عندنا (9.8 فريم بدل 13.4)، خلّه مطفّى.",
        values: OFF_ON },
    GameItem { var: "VICTORY_THIN", section: 3, en: "Thin lists (heads may be missing)", ar: "قوائم خفيفة (ممكن تختفي الرؤوس)",
        desc_en: "Records the game's draw lists on our threads: faster on most PCs; on some, heads did not draw.", desc_ar: "يسجّل أوامر رسم اللعبة على أنوية البرنامج: أسرع في أغلب الأجهزة، وفي بعضها ما انرسمت الرؤوس.",
        values: ON_OFF },
    GameItem { var: "VICTORY_JOIN_PARTS", section: 3, en: "Join parts", ar: "دمج الأجزاء",
        desc_en: "Joins small parts of the draw lists (goes with thin lists).", desc_ar: "يدمج الأجزاء الصغيرة من أوامر الرسم (يشتغل مع القوائم الخفيفة).",
        values: &[("8", "8", "8"), ("", "1 (off)", "1 (إيقاف)")] },
    GameItem { var: "VICTORY_ASYNC_SUBMIT", section: 3, en: "Async submit", ar: "إرسال غير متزامن",
        desc_en: "Needed for frame generation only when thin lists are off.", desc_ar: "يحتاجه توليد الإطارات بس إذا القوائم الخفيفة مطفّية.",
        values: OFF_ON },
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
        let off = BTreeMap::from([("skip_water".to_string(), true)]);
        let text = "VICTORY_SLOT_EVICT=0\nVICTORY_BUDGET_PACK=0\nVICTORY_TEST_CUSTOM=yes\n";
        let output = render_menu(&game, &fixed(&off), text);
        assert!(!output.contains("VICTORY_SLOT_EVICT"));
        assert!(!output.contains("VICTORY_BUDGET_PACK"));
        assert!(output.contains("VICTORY_TEST_CUSTOM=yes"));
        assert!(output.contains("VICTORY_SKIP_PIPELINES=5dc3b25986622949,6f225b641c5b0708"));
        assert!(!output.contains("VICTORY_LOAD_FIRST"));
        let sweep_off = BTreeMap::from([("sweep_15s".to_string(), false)]);
        assert!(render_menu(&game, &fixed(&sweep_off), "").contains("VICTORY_SWEEP_EVERY_MS=1500"));
        assert!(!render_menu(&game, &default_fixed(), "VICTORY_SWEEP_EVERY_MS=1500\n").contains("VICTORY_SWEEP_EVERY_MS"));
        let on = BTreeMap::from([("no_wait_resident".to_string(), true)]);
        assert!(render_menu(&game, &fixed(&on), "").contains("VICTORY_WAIT_RESIDENT=0"));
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
