//! CNF's in-game menu (F10): its options, as larp-game's settings.rs has them, on Sunline's
//! graphics pages when CNF is the engine. Sunline writes the choices into CNF's settings.ini
//! (`key = value`, `default` the game's own) and reads back what F10 changed.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// What an option is for in one short line, by its key; empty: its name says it. The full texts stay in the
/// tables (they come from the engine).
const BRIEF: &[(&str, &str, &str)] = &[
    ("resolution", "Applies at the next start.", "يُطبَّق في التشغيل التالي."),
    ("display_mode", "", ""),
    ("frame_rate", "", ""),
    ("upscaler_sharpening", "", ""),
    ("first_person", "", ""),
    ("first_person_fov", "", ""),
    ("hud_scale", "", ""),
    ("upscaler", "DLSS for NVIDIA cards, FSR for any card.", "DLSS لكروت NVIDIA، وFSR لأي كرت."),
    ("upscaler_mode", "Quality is clearer, performance is faster.", "الجودة أوضح، والأداء أسرع."),
    ("upscaler_sharpener", "What sharpens the picture after DLSS.", "الأداة التي تزيد حدة الصورة بعد DLSS."),
    ("neural_rendering", "More lifelike light and materials, at fewer frames. RTX cards with driver 610.88 or newer; downloaded once (745 MB).", "إضاءة ومواد أقرب للواقع، لكن بإطارات أقل. لكروت RTX بتعريف 610.88 أو أحدث، ويُنزَّل مرة واحدة (745 ميغابايت)."),
    ("neural_rendering_scale", "Lower is faster, with less detail.", "الأقل أسرع، وبتفاصيل أقل."),
    ("neural_rendering_strength", "Lower keeps more of the game's own light.", "الأقل يُبقي إضاءة اللعبة الأصلية أكثر."),
    ("neural_rendering_style", "Natural keeps the game's colours; the others add contrast.", "الطبيعي يحافظ على ألوان اللعبة، والبقية تزيد التباين."),
    ("neural_rendering_detail", "Lower is smoother.", "الأقل أنعم."),
    ("neural_rendering_preset", "B is lighter and faster than A.", "B أخف وأسرع من A."),
    ("ray_reconstruction", "Cleaner light and reflections, but heavier.", "إضاءة وانعكاسات أنظف، لكنها أثقل."),
    ("frame_generation", "Smoother motion. Needs upscaling on.", "حركة أنعم. يحتاج إلى تشغيل «رفع الدقة»."),
    ("frame_generator", "DLSS for RTX cards, FSR (2x) for any card, XeSS up to 4x on Intel Arc (after restarting the game).", "DLSS لكروت RTX، وFSR ‏(2x) لأي كرت، وXeSS حتى 4x على Intel Arc (بعد إعادة تشغيل اللعبة)."),
    ("reflex", "Less input delay. NVIDIA cards only.", "يقلل تأخير الاستجابة. لكروت NVIDIA فقط."),
    ("texture_detail", "Lighter textures save the card's memory.", "الخامات الأخف توفّر ذاكرة الكرت."),
    ("draw_scale", "Lower is lighter on the PC.", "الأقل أخف على الجهاز."),
    ("crowd_density", "Lower is lighter on the processor.", "الأقل أخف على المعالج."),
    ("traffic_density", "Lower is lighter on the processor.", "الأقل أخف على المعالج."),
    ("frame_pacing", "Smoother motion when frames drop under the cap; may add a little delay.", "حركة أنعم عندما تقل الإطارات عن الحد، وقد يزيد التأخير قليلًا."),
    ("rain_fix", "Brings back the rain missing in free roam.", "يعيد المطر المفقود في التجول الحر."),
    ("hdr", "Turn HDR on in Windows first. Applies at the next start.", "فعّل HDR في ويندوز أولًا. يُطبَّق في التشغيل التالي."),
    ("hdr_peak_brightness", "Set it to your screen's highest brightness.", "اجعله بقدر أقصى سطوع لشاشتك."),
    ("perf_alerts", "Tells you when memory or shaders cost you frames.", "ينبهك عندما تنقص إطاراتك بسبب الذاكرة أو الشيدرز."),
    ("record_threads", "Prepares the drawing on more cores.", "يجهّز الرسم على أنوية أكثر."),
    ("compute_queue", "Runs the game's calculations beside the drawing.", "يشغّل حسابات اللعبة بجانب الرسم."),
    ("shared_allocators", "Less work for the processor.", "يخفف العمل على المعالج."),
    ("enhanced_barriers", "Less work sending to the card.", "يخفف الإرسال إلى الكرت."),
    ("dstorage_cache", "Keeps textures on the drive (up to 32 GB) so that they load faster.", "يحفظ الخامات على القرص (حتى 32 غيغابايت) فتُحمَّل أسرع."),
    ("residency_high", "Fewer hitches when the card's memory is full.", "يقلل التعليق عند امتلاء ذاكرة الكرت."),
];

/// The short text for `key`; without one, the first sentence of its full text, and nothing for the game's own
/// settings whose full text only says that they were not tested.
pub fn brief(key: &str, en: &'static str, ar: &'static str) -> (&'static str, &'static str) {
    if let Some((_, en, ar)) = BRIEF.iter().find(|b| b.0 == key) {
        return (en, ar);
    }
    if ar.contains("لم يُختبر أثرها") {
        return ("", "");
    }
    let first = |t: &'static str| t.find(". ").map_or(t, |i| &t[..=i]);
    (first(en), first(ar))
}

pub struct CnfItem {
    pub key: &'static str,
    pub section: u8,
    pub en: &'static str,
    pub ar: &'static str,
    pub desc_en: &'static str,
    pub desc_ar: &'static str,
    /// (value in settings.ini, English, Arabic); the first is `default`.
    pub values: &'static [(&'static str, &'static str, &'static str)],
}

pub const CNF_ITEMS: &[CnfItem] = &[
    CnfItem { key: "resolution", section: 0, en: "Resolution", ar: "الدقة",
        desc_en: "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it). Applies at the next start.", desc_ar: "حجم الصورة التي تخرجها اللعبة: نافذتها وكل ما يُبنى على حجمها. يُطبَّق في التشغيل التالي.",
        values: &[("default", "Game's own", "الافتراضي"), ("3840x2160", "3840x2160", "3840x2160"), ("5120x1440", "5120x1440", "5120x1440"), ("3440x1440", "3440x1440", "3440x1440"), ("2560x1440", "2560x1440", "2560x1440"), ("1920x1080", "1920x1080", "1920x1080"), ("1664x936", "1664x936", "1664x936"), ("1280x720", "1280x720", "1280x720")] },
    CnfItem { key: "frame_rate", section: 0, en: "Frame-rate cap", ar: "حد الإطارات",
        desc_en: "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock. Applies at once.", desc_ar: "عدد الإطارات في الثانية الذي تستهدفه اللعبة. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("30", "30", "30"), ("40", "40", "40"), ("60", "60", "60")] },
    CnfItem { key: "upscaler", section: 0, en: "Upscaler", ar: "رافع الدقة",
        desc_en: "What upscales the picture: NVIDIA DLSS, AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1) or DittoSR (its folder dittosr beside larp.exe, or LARP_DITTOSR_PATH), in place of the title's own, which renders at two thirds of the output size (off). Applies with a short pause while the game remakes its picture.", desc_ar: "أداة رفع الدقة: DLSS من NVIDIA أو FSR من AMD أو DittoSR، بدل رافع الدقة الخاص باللعبة الذي يرسم بثلثي الحجم (إيقاف). يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("dlss", "dlss", "dlss"), ("fsr", "fsr", "fsr"), ("dittosr", "dittosr", "DittoSR")] },
    CnfItem { key: "upscaler_mode", section: 0, en: "Upscaler mode", ar: "وضع رفع الدقة",
        desc_en: "Render size while DLSS, FSR or DittoSR upscales, each side as a part of the output's: native 1 (anti-aliasing alone), ultra quality 0.77, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels. Applies with a short pause while the game remakes its picture.", desc_ar: "حجم الرسم عند رفع الدقة: كامل (تنعيم فقط) 1، جودة عالية جدًا 0.77، جودة 0.667، متوازن 0.58، أداء 0.5، أداء عالٍ 0.333. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("native", "native", "كامل"), ("ultra quality", "ultra quality", "جودة عالية جداً"), ("quality", "quality", "جودة"), ("balanced", "balanced", "متوازن"), ("performance", "performance", "أداء"), ("ultra performance", "ultra performance", "أداء عالٍ")] },
    CnfItem { key: "upscaler_sharpening", section: 0, en: "Upscaler sharpening", ar: "حدة الصورة",
        desc_en: "Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. DittoSR sharpens by its own dittosr.ini (sharpness). The title's own sharpening never runs with an upscaler. Applies at once.", desc_ar: "حدة الصورة بعد رفع الدقة: حدة FSR مع FSR، وحدة NVIDIA مع DLSS. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("0.1", "0.1", "0.1"), ("0.2", "0.2", "0.2"), ("0.3", "0.3", "0.3"), ("0.4", "0.4", "0.4"), ("0.5", "0.5", "0.5"), ("0.6", "0.6", "0.6"), ("0.7", "0.7", "0.7"), ("0.8", "0.8", "0.8"), ("0.9", "0.9", "0.9"), ("1", "1", "1")] },
    CnfItem { key: "hud_placement", section: 0, en: "HUD placement", ar: "مكان الرادار (شاشات عريضة)",
        desc_en: "Experimental radar placement on native ultrawide output. Applies at once.", desc_ar: "تجريبي: موضع الرادار على الشاشات العريضة. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("centered", "centered", "بالوسط"), ("screen edges", "screen edges", "أطراف الشاشة")] },
    CnfItem { key: "hud_scale", section: 0, en: "HUD scale", ar: "حجم الرادار",
        desc_en: "Experimental radar size, anchored at the bottom left. Applies at once.", desc_ar: "تجريبي: حجم الرادار، مثبّت أسفل اليسار. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("50%", "50%", "50%"), ("75%", "75%", "75%"), ("100%", "100%", "100%"), ("125%", "125%", "125%"), ("150%", "150%", "150%")] },
    CnfItem { key: "exposure", section: 0, en: "Exposure (EV)", ar: "الإضاءة العامة (EV)",
        desc_en: "Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting. Applies at once.", desc_ar: "يفتّح الصورة كلها أو يعتّمها. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("-2.0", "-2.0", "-2.0"), ("-1.5", "-1.5", "-1.5"), ("-1.0", "-1.0", "-1.0"), ("-0.75", "-0.75", "-0.75"), ("-0.5", "-0.5", "-0.5"), ("-0.25", "-0.25", "-0.25"), ("0.0", "0.0", "0.0"), ("+0.25", "+0.25", "+0.25"), ("+0.5", "+0.5", "+0.5"), ("+0.75", "+0.75", "+0.75"), ("+1.0", "+1.0", "+1.0"), ("+1.5", "+1.5", "+1.5"), ("+2.0", "+2.0", "+2.0")] },
    CnfItem { key: "frame_generation", section: 1, en: "Frame generation", ar: "توليد الإطارات",
        desc_en: "Pictures generated between the title's frames: one to five to each (2x to 6x; FSR and DittoSR make one). Needs DLSS, FSR or DittoSR upscaling. Applies at once.", desc_ar: "إطارات تُولَّد بين إطارات اللعبة، ويتطلب رفع الدقة. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("2x", "2x", "2x"), ("3x", "3x", "3x"), ("4x", "4x", "4x"), ("5x", "5x", "5x"), ("6x", "6x", "6x")] },
    CnfItem { key: "frame_generator", section: 1, en: "Frame generator", ar: "مولّد الإطارات",
        desc_en: "What generates the pictures between the title's frames: NVIDIA DLSS frame generation, AMD FSR's, MVFG, the layer's own (any card, up to 6x), or DittoSR's (its ini's frame_gen=1). Each works with each upscaler. Applies at once.", desc_ar: "أداة توليد الإطارات: DLSS أو FSR أو MVFG أو مولّد CNF (لأي كرت، حتى 6x) أو DittoSR. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("dlss", "dlss", "dlss"), ("fsr", "fsr", "fsr"), ("mvfg", "mvfg", "MVFG"), ("ditto", "ditto", "DittoSR")] },
    CnfItem { key: "reflex", section: 0, en: "NVIDIA Reflex", ar: "NVIDIA Reflex",
        desc_en: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards. Applies at once.", desc_ar: "يقلل التأخير بين ضغطك على الزر وظهور أثره، ووضع Boost يُبقي الكرت على أعلى سرعة. لكروت NVIDIA. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل"), ("boost", "boost", "Boost")] },
    CnfItem { key: "texture_detail", section: 0, en: "Texture detail", ar: "دقة الخامات المحمّلة",
        desc_en: "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9). Applies at once.", desc_ar: "تُحمَّل الخامات أخف بمستوى أو مستويين، وكل مستوى يوفّر نحو ثلاثة أرباع ذاكرتها في الكرت. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("full", "full", "كاملة"), ("1 level down", "1 level down", "أقل بمستوى"), ("2 levels down", "2 levels down", "أقل بمستويين")] },
    CnfItem { key: "nvapi_cvv", section: 0, en: "NVAPI CPU-Visible VRAM (CVV)", ar: "ذاكرة كرت يراها المعالج (CVV)",
        desc_en: "Opt-in NVIDIA NVAPI CPU-visible VRAM for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 GPU_UPLOAD is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50). Off by default; takes effect on next start. Applies at the next start.", desc_ar: "لكروت NVIDIA مع Resizable BAR: ذاكرة كرت يستطيع المعالج الكتابة فيها مباشرة. يُطبَّق في التشغيل التالي.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "first_person", section: 0, en: "First-person view", ar: "منظور الشخص الأول",
        desc_en: "The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F7 switches it too. Game build 1.0.2.1 only. Applies at once.", desc_ar: "منظور الشخص الأول الخاص باللعبة. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "scaling_mode", section: 2, en: "Render scale (title's)", ar: "نسبة دقة الرسم (إعداد اللعبة)",
        desc_en: "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead. Applies with a short pause while the game remakes its picture.", desc_ar: "يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("1/1", "1/1", "1/1"), ("1/2", "1/2", "1/2"), ("2/3", "2/3", "2/3"), ("3/4", "3/4", "3/4"), ("4/5", "4/5", "4/5"), ("5/6", "5/6", "5/6"), ("7/8", "7/8", "7/8"), ("9/10", "9/10", "9/10"), ("11/12", "11/12", "11/12"), ("14/15", "14/15", "14/15"), ("29/30", "29/30", "29/30")] },
    CnfItem { key: "taa", section: 2, en: "Temporal anti-aliasing", ar: "تنعيم الحواف الزمني (TAA)",
        desc_en: "The title's temporal anti-aliasing: 0 turns it off, above 0 on. Under DLSS, FSR and DittoSR the title already runs its FidelityFX path instead of its own TAA2 pass, so leave it at default (the title's own value). Applies with a short pause while the game remakes its picture.", desc_ar: "يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2")] },
    CnfItem { key: "motion_blur", section: 2, en: "Motion blur", ar: "ضبابية الحركة",
        desc_en: "The title's motion blur. Applies with a short pause while the game remakes its picture.", desc_ar: "يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "motion_blur_limit", section: 2, en: "Motion blur limit", ar: "حد ضبابية الحركة",
        desc_en: "Longest blur, the limit of the motion blur's length (the title's default is 16). Applies at once.", desc_ar: "يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("4", "4", "4"), ("8", "8", "8"), ("12", "12", "12"), ("16", "16", "16"), ("24", "24", "24"), ("32", "32", "32")] },
    CnfItem { key: "motion_blur_scale", section: 2, en: "Motion blur scale", ar: "قوة ضبابية الحركة",
        desc_en: "Strength of the motion blur, a factor on its length (the title's default is 1). Applies at once.", desc_ar: "يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2")] },
    CnfItem { key: "gamma", section: 2, en: "Gamma", ar: "الجاما",
        desc_en: "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6). Applies at once.", desc_ar: "يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3"), ("4", "4", "4"), ("5", "5", "5"), ("6", "6", "6"), ("7", "7", "7"), ("8", "8", "8"), ("9", "9", "9"), ("10", "10", "10"), ("11", "11", "11"), ("12", "12", "12"), ("13", "13", "13"), ("14", "14", "14"), ("15", "15", "15"), ("16", "16", "16"), ("17", "17", "17"), ("18", "18", "18"), ("19", "19", "19"), ("20", "20", "20"), ("21", "21", "21"), ("22", "22", "22"), ("23", "23", "23"), ("24", "24", "24"), ("25", "25", "25"), ("26", "26", "26"), ("27", "27", "27"), ("28", "28", "28"), ("29", "29", "29"), ("30", "30", "30")] },
    CnfItem { key: "sync_interval", section: 2, en: "Sync interval", ar: "مزامنة الشاشة",
        desc_en: "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0. Applies with a short pause while the game remakes its picture.", desc_ar: "يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3"), ("4", "4", "4")] },
    CnfItem { key: "desired_fps", section: 2, en: "Desired frame rate", ar: "الإطارات المطلوبة",
        desc_en: "A frame rate the title keeps beside the cap; no reader of it was found. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("30", "30", "30"), ("40", "40", "40"), ("60", "60", "60")] },
    CnfItem { key: "directional_shadow_quality", section: 3, en: "Sun shadow quality", ar: "جودة ظل الشمس",
        desc_en: "Quality of the sun's shadows. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "global_illumination_quality", section: 4, en: "Global illumination quality", ar: "جودة الإضاءة العامة (GI)",
        desc_en: "Quality of the global illumination. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "graphics_quality_preset", section: 2, en: "Graphics quality preset", ar: "مستوى الجودة العام",
        desc_en: "The title's graphics preset number; no reader of it was found. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3")] },
    CnfItem { key: "lighting_quality", section: 4, en: "Lighting quality", ar: "جودة الإضاءة",
        desc_en: "Quality of the lighting. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "local_shadow_quality", section: 3, en: "Local shadow quality", ar: "جودة الظلال القريبة",
        desc_en: "Quality of the shadows of local lights. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "mirror_quality", section: 4, en: "Mirror quality", ar: "جودة المرايا",
        desc_en: "Quality of mirror reflections. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "particle_quality", section: 6, en: "Particle quality", ar: "جودة الجزيئات",
        desc_en: "Quality of particles. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "reflection_quality", section: 4, en: "Reflection quality", ar: "جودة الانعكاسات",
        desc_en: "Quality of reflections. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "subsurface_scatter_quality", section: 4, en: "Subsurface scattering", ar: "تشتت الضوء تحت الجلد",
        desc_en: "Quality of subsurface scattering (skin and the like). The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "tessellation", section: 6, en: "Tessellation", ar: "التقسيم (Tessellation)",
        desc_en: "Tessellation level. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "texture_quality", section: 5, en: "Texture quality", ar: "جودة الخامات",
        desc_en: "Texture quality; no reader of it was found. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "volumetrics_quality", section: 4, en: "Volumetrics quality", ar: "جودة الضباب والدخان",
        desc_en: "Quality of volumetric effects (fog, light shafts). The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "water_quality", section: 6, en: "Water quality", ar: "جودة الماء",
        desc_en: "Quality of water. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "async_compute_enabled", section: 7, en: "Asynchronous compute", ar: "الحساب غير المتزامن",
        desc_en: "Lets the title run work on its asynchronous compute queue. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "alpha_transmission", section: 4, en: "Light through thin surfaces", ar: "مرور الضوء من الأسطح الرقيقة",
        desc_en: "Quality of light through thin surfaces (leaves, cloth). The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "bvh_quality", section: 4, en: "Ray-tracing structure quality", ar: "جودة بنية تتبّع الأشعة",
        desc_en: "Quality of the ray-tracing structures. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "damage_models_enabled", section: 6, en: "Damage models", ar: "نماذج الضرر",
        desc_en: "Damage models of vehicles and objects. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "decal_quality", section: 6, en: "Decal quality", ar: "جودة الملصقات والآثار",
        desc_en: "Quality of decals. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "decoration_texture_shift", section: 5, en: "Decoration texture shift", ar: "تصغير خامات الزينة",
        desc_en: "Resolution of decoration textures, as a power-of-two shift down. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3")] },
    CnfItem { key: "deepsurface_quality", section: 6, en: "Deep surface quality", ar: "جودة الأسطح العميقة",
        desc_en: "Quality of deep surfaces (snow, mud, sand that deforms). The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "directional_screen_space_shadow_quality", section: 3, en: "Sun screen-space shadows", ar: "ظلال الشمس على الشاشة",
        desc_en: "Quality of the sun's screen-space shadows. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3")] },
    CnfItem { key: "fur_display_quality", section: 6, en: "Fur display quality", ar: "جودة الفرو",
        desc_en: "Quality of fur. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "grass_lod", section: 6, en: "Grass detail distance", ar: "مسافة تفاصيل العشب",
        desc_en: "Distance scale of grass detail. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "hair_gpu_memory_budget", section: 6, en: "Hair memory budget", ar: "ذاكرة الشعر",
        desc_en: "Memory budget of hair on the card. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "hair_simulation_quality", section: 6, en: "Hair simulation quality", ar: "محاكاة الشعر",
        desc_en: "Quality of the hair simulation. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "object_detail_distance", section: 5, en: "Object detail distance", ar: "مسافة تفاصيل الأشياء",
        desc_en: "Distance scale of object detail. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_all", section: 5, en: "Texture distance, all", ar: "مسافة الخامات: الكل",
        desc_en: "Texture detail distance scale, all textures. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_high_mat", section: 5, en: "Texture distance, high mat.", ar: "مسافة الخامات: المواد العالية",
        desc_en: "Texture detail distance scale, high-detail materials. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.0625", "0.0625", "0.0625"), ("0.125", "0.125", "0.125"), ("0.1875", "0.1875", "0.1875"), ("0.25", "0.25", "0.25"), ("0.375", "0.375", "0.375"), ("0.5", "0.5", "0.5"), ("1", "1", "1")] },
    CnfItem { key: "texture_distance_medium_mat", section: 5, en: "Texture distance, medium mat.", ar: "مسافة الخامات: المواد المتوسطة",
        desc_en: "Texture detail distance scale, medium-detail materials. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.125", "0.125", "0.125"), ("0.25", "0.25", "0.25"), ("0.375", "0.375", "0.375"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("2", "2", "2")] },
    CnfItem { key: "texture_distance_low_mat", section: 5, en: "Texture distance, low mat.", ar: "مسافة الخامات: المواد المنخفضة",
        desc_en: "Texture detail distance scale, low-detail materials. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_buildings", section: 5, en: "Texture distance, buildings", ar: "مسافة الخامات: المباني",
        desc_en: "Texture detail distance scale, buildings. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_objects", section: 5, en: "Texture distance, objects", ar: "مسافة الخامات: الأشياء",
        desc_en: "Texture detail distance scale, objects. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_hd_models", section: 5, en: "Texture distance, HD models", ar: "مسافة الخامات: النماذج العالية",
        desc_en: "Texture detail distance scale, high-detail models. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_lone_hd", section: 5, en: "Texture distance, lone HD", ar: "مسافة الخامات: العالية المنفردة",
        desc_en: "Texture detail distance scale, high-detail models without a parent. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_distance_distant", section: 5, en: "Texture distance, distant", ar: "مسافة الخامات: البعيد",
        desc_en: "Texture detail distance scale, distant models. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0.5", "0.5", "0.5"), ("1", "1", "1"), ("1.5", "1.5", "1.5"), ("2", "2", "2"), ("3", "3", "3"), ("4", "4", "4"), ("8", "8", "8")] },
    CnfItem { key: "texture_distance_far_1", section: 5, en: "Texture distance, far 1", ar: "مسافة الخامات: بعيد 1",
        desc_en: "Texture detail distance scale, far models, level 1. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3"), ("4", "4", "4"), ("6", "6", "6"), ("8", "8", "8"), ("16", "16", "16")] },
    CnfItem { key: "texture_distance_far_2", section: 5, en: "Texture distance, far 2", ar: "مسافة الخامات: بعيد 2",
        desc_en: "Texture detail distance scale, far models, level 2. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("2", "2", "2"), ("4", "4", "4"), ("6", "6", "6"), ("8", "8", "8"), ("12", "12", "12"), ("16", "16", "16"), ("32", "32", "32")] },
    CnfItem { key: "texture_distance_far_3", section: 5, en: "Texture distance, far 3", ar: "مسافة الخامات: بعيد 3",
        desc_en: "Texture detail distance scale, far models, level 3. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("4", "4", "4"), ("8", "8", "8"), ("12", "12", "12"), ("16", "16", "16"), ("24", "24", "24"), ("32", "32", "32"), ("64", "64", "64")] },
    CnfItem { key: "texture_distance_far_4", section: 5, en: "Texture distance, far 4", ar: "مسافة الخامات: بعيد 4",
        desc_en: "Texture detail distance scale, far models, level 4. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("8", "8", "8"), ("16", "16", "16"), ("24", "24", "24"), ("32", "32", "32"), ("48", "48", "48"), ("64", "64", "64"), ("128", "128", "128")] },
    CnfItem { key: "small_cull_threshold", section: 5, en: "Small object cull size", ar: "حذف الأشياء الصغيرة",
        desc_en: "Size under which small objects are not drawn. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("0.5", "0.5", "0.5"), ("1", "1", "1"), ("2", "2", "2"), ("4", "4", "4")] },
    CnfItem { key: "texture_upgrades_a_frame", section: 5, en: "Texture upgrades a frame", ar: "تحسين الخامات في كل إطار",
        desc_en: "Texture detail upgrades the streamer makes a frame at most. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("1", "1", "1"), ("2", "2", "2"), ("5", "5", "5"), ("10", "10", "10"), ("20", "20", "20"), ("40", "40", "40")] },
    CnfItem { key: "texture_streaming_quality", section: 5, en: "Texture streaming quality", ar: "جودة تحميل الخامات",
        desc_en: "Quality of texture streaming. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "lens_flares_screen_res_div_exponent", section: 2, en: "Lens flare resolution shift", ar: "تصغير وهج العدسة",
        desc_en: "Resolution of lens flares, as a power-of-two division of the screen. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3"), ("4", "4", "4")] },
    CnfItem { key: "people_texture_limit", section: 5, en: "People texture limit", ar: "حد خامات الناس",
        desc_en: "Highest texture quality of people. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "people_props_texture_limit", section: 5, en: "People props texture limit", ar: "حد خامات إكسسوارات الناس",
        desc_en: "Highest texture quality of people's props. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "pom_quality", section: 6, en: "Parallax occlusion quality", ar: "جودة عمق الأسطح (POM)",
        desc_en: "Quality of parallax occlusion mapping. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "rt_directional_shadows", section: 3, en: "Ray-traced sun shadows", ar: "ظل الشمس بتتبّع الأشعة",
        desc_en: "Ray-traced shadows of the sun. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "rt_local_shadows", section: 3, en: "Ray-traced local shadows", ar: "الظلال القريبة بتتبّع الأشعة",
        desc_en: "Ray-traced shadows of local lights. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "rt_lod_light_shadows", section: 3, en: "Ray-traced distant lights", ar: "الأضواء البعيدة بتتبّع الأشعة",
        desc_en: "Ray-traced shadows of distant lights. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "rt_dynamic_shadows", section: 3, en: "Ray-traced moving shadows", ar: "ظلال الأشياء المتحركة بتتبّع الأشعة",
        desc_en: "Ray-traced shadows of moving objects. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "shadow_alpha_shadow_quality", section: 3, en: "See-through shadow quality", ar: "جودة ظلال الأشياء الشفافة",
        desc_en: "Quality of shadows of see-through surfaces. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "shadow_alpha_tinted_shadows", section: 3, en: "Tinted see-through shadows", ar: "ظلال ملوّنة للشفاف",
        desc_en: "Tinted shadows of see-through surfaces. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "shadow_grass_shadows", section: 3, en: "Grass shadows", ar: "ظلال العشب",
        desc_en: "Quality of grass shadows. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "shadow_long_shadows", section: 3, en: "Long shadows", ar: "الظلال الطويلة",
        desc_en: "Long shadows. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "shadow_particle_shadows", section: 3, en: "Particle shadows", ar: "ظلال الجزيئات",
        desc_en: "Shadows of particles. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "shadow_soft_shadows", section: 3, en: "Soft shadows", ar: "نعومة الظلال",
        desc_en: "Soft shadows. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "sharpen_intensity", section: 2, en: "Sharpening strength (adv.)", ar: "قوة الحدة (إعداد اللعبة)",
        desc_en: "A second sharpening strength, of the advanced part; no reader of it was found. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("0.25", "0.25", "0.25"), ("0.5", "0.5", "0.5"), ("0.75", "0.75", "0.75"), ("1", "1", "1"), ("1.25", "1.25", "1.25"), ("1.5", "1.5", "1.5"), ("2", "2", "2")] },
    CnfItem { key: "ssro_sample_count", section: 4, en: "Screen-space samples", ar: "عينات الشاشة",
        desc_en: "Samples of the screen-space reflection and occlusion. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("1", "1", "1"), ("2", "2", "2"), ("4", "4", "4"), ("8", "8", "8")] },
    CnfItem { key: "transfer_queues_enabled", section: 7, en: "Transfer queues", ar: "طوابير النقل",
        desc_en: "Lets the title use its transfer queues. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "tree_quality", section: 6, en: "Tree quality", ar: "جودة الأشجار",
        desc_en: "Quality of trees. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "tree_tessellation_enabled", section: 6, en: "Tree tessellation", ar: "تقسيم الأشجار",
        desc_en: "Tessellation of trees. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "imposter_quality", section: 5, en: "Imposter quality", ar: "جودة النماذج البعيدة المسطّحة",
        desc_en: "Quality of imposters (flat stand-ins for distant objects). The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "vehicle_lod_bias", section: 5, en: "Vehicle detail bias", ar: "تفاصيل المركبات",
        desc_en: "Detail bias of vehicles. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("-1", "-1", "-1"), ("-0.5", "-0.5", "-0.5"), ("0", "0", "0"), ("0.5", "0.5", "0.5"), ("1", "1", "1")] },
    CnfItem { key: "vehicle_texture_limit", section: 5, en: "Vehicle texture limit", ar: "حد خامات المركبات",
        desc_en: "Highest texture quality of vehicles. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "vehicle_hd_count", section: 5, en: "High-detail vehicles", ar: "عدد المركبات عالية التفاصيل",
        desc_en: "Vehicles in high detail at once. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3"), ("4", "4", "4"), ("6", "6", "6"), ("8", "8", "8")] },
    CnfItem { key: "volumetrics_lighting_quality", section: 4, en: "Volumetric lighting quality", ar: "جودة إضاءة الضباب",
        desc_en: "Quality of the lighting of volumetric effects. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "volumetrics_raymarch_resolution_unclamped", section: 4, en: "Volumetric full resolution", ar: "الضباب بالدقة الكاملة",
        desc_en: "Ray marching of volumetric effects at an unclamped resolution. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "water_lighting_quality", section: 6, en: "Water lighting quality", ar: "جودة إضاءة الماء",
        desc_en: "Quality of the lighting of water. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "water_reflection_res_x", section: 6, en: "Water reflection width", ar: "عرض انعكاس الماء",
        desc_en: "Width of the water reflection. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("256", "256", "256"), ("512", "512", "512"), ("1024", "1024", "1024"), ("2048", "2048", "2048")] },
    CnfItem { key: "water_reflection_res_y", section: 6, en: "Water reflection height", ar: "طول انعكاس الماء",
        desc_en: "Height of the water reflection. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("128", "128", "128"), ("256", "256", "256"), ("512", "512", "512"), ("1024", "1024", "1024")] },
    CnfItem { key: "water_reflection_ssr", section: 6, en: "Water screen-space reflection", ar: "انعكاس الماء من الشاشة",
        desc_en: "Screen-space reflections on water. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "water_simulation_quality", section: 6, en: "Water simulation quality", ar: "محاكاة الماء",
        desc_en: "Quality of the water simulation. The game's own setting; its effect on PC is not tested. Applies with a short pause while the game remakes its picture.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق مع توقف قصير ريثما تُعاد بناء الصورة.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "water_surface_wave_sim_quality", section: 6, en: "Water wave simulation", ar: "محاكاة الأمواج",
        desc_en: "Quality of the water surface wave simulation. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "water_tessellation_quality", section: 6, en: "Water tessellation", ar: "تقسيم سطح الماء",
        desc_en: "Tessellation of water. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "weapon_texture_limit", section: 5, en: "Weapon texture limit", ar: "حد خامات الأسلحة",
        desc_en: "Highest texture quality of weapons. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "world_height_shadow_quality", section: 3, en: "Height-map shadow quality", ar: "ظلال التضاريس",
        desc_en: "Quality of the world height-map shadows. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("0", "0", "0"), ("1", "1", "1"), ("2", "2", "2"), ("3", "3", "3")] },
    CnfItem { key: "map_msaa", section: 7, en: "Map multisampling", ar: "تنعيم الخريطة",
        desc_en: "Multisampling of the map. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "vrs_enabled", section: 7, en: "Variable-rate shading", ar: "التظليل المتغيّر (VRS)",
        desc_en: "Variable-rate shading. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("off", "off", "إيقاف"), ("on", "on", "تشغيل")] },
    CnfItem { key: "timecycle_quality", section: 4, en: "Time-of-day quality", ar: "جودة دورة الوقت",
        desc_en: "Quality of the time-of-day effects. The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("low", "low", "منخفض"), ("medium", "medium", "متوسط"), ("high", "high", "عالٍ"), ("ultra", "ultra", "أقصى")] },
    CnfItem { key: "texture_level_bias", section: 5, en: "Texture level bias", ar: "انحياز مستوى الخامات",
        desc_en: "Texture level bias added by hand (below 0 sharper, above 0 blurrier). The game's own setting; its effect on PC is not tested. Applies at once.", desc_ar: "من إعدادات اللعبة نفسها، ولم يُختبر أثرها على الكمبيوتر. يُطبَّق فورًا.",
        values: &[("default", "Game's own", "الافتراضي"), ("-2", "-2", "-2"), ("-1", "-1", "-1"), ("-0.5", "-0.5", "-0.5"), ("0", "0", "0"), ("0.5", "0.5", "0.5"), ("1", "1", "1")] },
];

/// The engine's data folder: `%LOCALAPPDATA%\\larp\\data` for CNF, `%LOCALAPPDATA%\\vodka\\data`
/// for Vodka (Sunline gives it its own through LARP_DATA_DIR, so the two never share a cache).
pub fn data_dir(root: &str) -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join(root).join("data")
}

/// The engine's settings file: `<data>\\7952987A\\settings.ini`.
pub fn file(root: &str) -> PathBuf {
    data_dir(root).join("7952987A").join("settings.ini")
}

/// The value chosen for `key`: Sunline's, else `default`.
pub fn value<'a>(chosen: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    chosen.get(key).map(String::as_str).unwrap_or("default")
}

/// The original values F10 writes by name where our list has them as `default`: without these a
/// choice put back in the game came back as Sunline's older one at the next start.
const ORIGINAL: &[(&str, &str)] = &[
    ("texture_sharpness", "sharp"), ("first_person_key", "f7"), ("controller_speaker", "on"),
    ("neural_rendering", "off"), ("neural_rendering_scale", "100%"), ("neural_rendering_strength", "100%"),
    ("neural_rendering_style", "natural"), ("neural_rendering_detail", "100%"), ("neural_rendering_skin_detail", "auto"),
    ("neural_rendering_local_tone", "0%"), ("neural_rendering_preset", "auto"), ("neural_rendering_passes", "1x"),
    ("color_filter", "0%"), ("hdr_peak_brightness", "1000"), ("hdr_brightness", "50"), ("hdr_black_level", "50"),
    ("hdr_paper_white", "150"), ("right_stick_sensitivity", "100%"), ("right_stick_curve", "linear"),
    ("left_stick_sensitivity", "100%"), ("left_stick_curve", "linear"), ("panel_position", "top-left"),
    ("panel_scale", "100%"), ("overlay_opacity", "80%"), ("menu_scale", "100%"), ("perf_alerts", "auto"),
];

/// `key = value` lines of a settings.ini, keys of ours only.
pub fn read(text: &str, items: &[CnfItem]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            let (k, v) = (k.trim(), v.trim());
            if let Some(item) = items.iter().find(|i| i.key == k) {
                if item.values.iter().any(|(x, _, _)| x.eq_ignore_ascii_case(v)) {
                    out.insert(k.to_owned(), v.to_owned());
                } else if ORIGINAL.iter().any(|(key, original)| *key == k && original.eq_ignore_ascii_case(v)) {
                    out.insert(k.to_owned(), "default".to_owned());
                }
            }
        }
    }
    out
}

/// `text` with every option of ours set to `chosen`'s value: a line that has the key is
/// changed in place (its comments kept), a missing key is added at the end.
pub fn write(text: &str, chosen: &BTreeMap<String, String>, items: &[CnfItem]) -> String {
    let mut seen = Vec::new();
    let mut out: Vec<String> = text
        .lines()
        .map(|line| {
            let body = line.split(';').next().unwrap_or("");
            if let Some((k, _)) = body.split_once('=') {
                let k = k.trim();
                if items.iter().any(|i| i.key == k) {
                    seen.push(k.to_owned());
                    return format!("{k} = {}", value(chosen, k));
                }
            }
            line.to_owned()
        })
        .collect();
    let mut first = true;
    for item in items.iter().filter(|i| !seen.iter().any(|s| s == i.key)) {
        if first {
            out.push(String::new());
            out.push("; Sunline".to_owned());
            first = false;
        }
        out.push(format!("{} = {}", item.key, value(chosen, item.key)));
    }
    out.join("\r\n") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_file_keeps_its_comments_and_takes_our_values() {
        let text = "; c\r\n[picture]\r\nupscaler = default\r\nreflex = on\r\n[layer]\r\npipeline_cache_dir = D:\\x\r\n";
        let mut chosen = BTreeMap::new();
        chosen.insert("upscaler".to_owned(), "dlss".to_owned());
        let out = write(text, &chosen, CNF_ITEMS);
        assert!(out.contains("upscaler = dlss"));
        assert!(out.contains("reflex = default"));
        assert!(out.contains("pipeline_cache_dir = D:\\x"));
        assert!(out.contains("; c"));
        assert!(out.contains("tree_quality = default"));
        let back = read(&out, CNF_ITEMS);
        assert_eq!(back.get("upscaler").map(String::as_str), Some("dlss"));
        assert_eq!(back.get("reflex").map(String::as_str), Some("default"));
    }

    #[test]
    fn an_original_value_chosen_in_the_game_is_ours_again() {
        let items = crate::vodka_settings::VODKA_ITEMS;
        let read = read("texture_sharpness = sharp\r\npanel_position = top-left\r\noverlay_opacity = 45%\r\nanisotropic_filtering = on\r\n", items);
        assert_eq!(read.get("texture_sharpness").map(String::as_str), Some("default"));
        assert_eq!(read.get("panel_position").map(String::as_str), Some("default"));
        assert_eq!(read.get("anisotropic_filtering").map(String::as_str), Some("on"));
        assert_eq!(read.get("overlay_opacity"), None);
        for (key, original) in ORIGINAL {
            let item = items.iter().find(|i| i.key == *key).unwrap_or_else(|| panic!("{key}"));
            assert!(!item.values.iter().any(|v| v.0 == *original), "{key} has {original} already");
        }
    }

    #[test]
    fn every_item_has_a_section_and_default_first() {
        for i in CNF_ITEMS.iter().chain(crate::vodka_settings::VODKA_ITEMS) {
            assert!(i.section < 11, "{}", i.key);
            assert_eq!(i.values[0].0, "default", "{}", i.key);
        }
    }
}
