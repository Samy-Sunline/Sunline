//! What Sunline Engine 5.0's own menu (F10) has beside the list of 4.0 ([`ENGINE_ITEMS`]): options it does not
//! have, options with other values, and its new ones. The values are generated from its source.

use crate::f10::Item;
use crate::engine_settings::ENGINE_ITEMS;
use std::sync::LazyLock;

/// The options of Sunline Engine 5.0.
pub static ENGINE5_ITEMS: LazyLock<Vec<Item>> = LazyLock::new(|| {
    let mut all: Vec<Item> = Vec::new();
    for item in ENGINE_ITEMS.iter().filter(|i| !GONE.contains(&i.key)) {
        let values = VALUES.iter().find(|v| v.0 == item.key).map_or(item.values, |v| v.1);
        all.push(Item { values, ..*item });
        // Its DLSS 5 rows where 4.0 has its own: under the resolution.
        if item.key == "neural_rendering_scale" {
            all.extend(NEW.iter().filter(|n| n.section == 8).copied());
        }
        // The two cameras' angles together.
        if item.key == "first_person_fov" {
            all.extend(NEW.iter().filter(|n| n.key == "third_person_fov").copied());
        }
    }
    all.extend(NEW.iter().filter(|n| n.section != 8 && n.key != "third_person_fov").copied());
    all
});

/// Choices of 4.0 that 5.0 has under another name, to carry over once: what each is called there.
pub const RENAMED: &[(&str, &str)] = &[
    ("neural_rendering_strength", "nr_intensity"),
    ("neural_rendering_style", "nr_style"),
    ("neural_rendering_detail", "nr_structure"),
    ("neural_rendering_skin_detail", "nr_skin"),
    ("neural_rendering_local_tone", "nr_tone"),
];

const GONE: &[&str] = &[
    "anisotropic_filtering",
    "anti_lag",
    "color_filter",
    "controller_speaker",
    "first_person_key",
    "frame_pacing",
    "left_stick_curve",
    "left_stick_sensitivity",
    "menu_scale",
    "neural_rendering_auto_mask",
    "neural_rendering_detail",
    "neural_rendering_local_tone",
    "neural_rendering_passes",
    "neural_rendering_preset",
    "neural_rendering_skin_detail",
    "neural_rendering_strength",
    "neural_rendering_style",
    "overlay_opacity",
    "panel_position",
    "right_stick_curve",
    "right_stick_sensitivity",
    "shadow_smoothing",
    "texture_sharpness",
];

type Values = &'static [(&'static str, &'static str, &'static str)];

const VALUES: &[(&str, Values)] = &[
    ("resolution", &[("default", "Original", "الأصلي"), ("5120x2160", "5120x2160", "5120x2160"), ("5120x1440", "5120x1440", "5120x1440"), ("3840x2400", "3840x2400", "3840x2400"), ("3840x2160", "3840x2160", "3840x2160"), ("3840x1600", "3840x1600", "3840x1600"), ("3840x1200", "3840x1200", "3840x1200"), ("3840x1080", "3840x1080", "3840x1080"), ("3440x1440", "3440x1440", "3440x1440"), ("2880x1920", "2880x1920", "2880x1920"), ("2880x1800", "2880x1800", "2880x1800"), ("2560x1600", "2560x1600", "2560x1600"), ("2560x1440", "2560x1440", "2560x1440"), ("2560x1080", "2560x1080", "2560x1080"), ("2160x1440", "2160x1440", "2160x1440"), ("1920x1200", "1920x1200", "1920x1200"), ("1920x1080", "1920x1080", "1920x1080"), ("1920x800", "1920x800", "1920x800"), ("1680x1050", "1680x1050", "1680x1050"), ("1664x936", "1664x936", "1664x936"), ("1600x1200", "1600x1200", "1600x1200"), ("1600x900", "1600x900", "1600x900"), ("1440x1080", "1440x1080", "1440x1080"), ("1440x900", "1440x900", "1440x900"), ("1280x960", "1280x960", "1280x960"), ("1280x800", "1280x800", "1280x800"), ("1280x720", "1280x720", "1280x720")]),
    ("hdr", &[("default", "Original", "الأصلي"), ("off", "Off", "إيقاف"), ("on", "On", "تشغيل"), ("renodx", "RenoDX", "RenoDX")]),
    ("frame_rate", &[("default", "60 (Original)", "60 (الأصلي)"), ("20", "20", "20"), ("25", "25", "25"), ("30", "30", "30"), ("40", "40", "40"), ("60", "60", "60"), ("80", "80", "80"), ("100", "100", "100"), ("120", "120", "120"), ("144", "144", "144"), ("240", "240", "240")]),
    ("upscaler_sharpener", &[("default", "Original", "الأصلي"), ("rcas", "RCAS", "RCAS"), ("cas", "CAS", "CAS")]),
    ("neural_rendering", &[("default", "Off", "إيقاف"), ("on", "On", "تشغيل"), ("force on", "Always on", "دائمًا")]),
    ("neural_rendering_scale", &[("default", "Original (70%)", "الأصلي (70%)"), ("25%", "25%", "25%"), ("30%", "30%", "30%"), ("35%", "35%", "35%"), ("40%", "40%", "40%"), ("45%", "45%", "45%"), ("50%", "50%", "50%"), ("55%", "55%", "55%"), ("60%", "60%", "60%"), ("65%", "65%", "65%"), ("70%", "70%", "70%"), ("75%", "75%", "75%"), ("80%", "80%", "80%"), ("85%", "85%", "85%"), ("90%", "90%", "90%"), ("95%", "95%", "95%"), ("100%", "100%", "100%")]),
    ("ray_reconstruction", &[("default", "Original", "الأصلي"), ("off", "Off", "إيقاف"), ("on", "On", "تشغيل"), ("force on", "Always on", "دائمًا")]),
    ("first_person", &[("default", "Original", "الأصلي"), ("off", "Off", "إيقاف"), ("on", "Everywhere", "في كل مكان")]),
    ("first_person_fov", &[("default", "Original", "الأصلي"), ("70", "70°", "70°"), ("71", "71°", "71°"), ("72", "72°", "72°"), ("73", "73°", "73°"), ("74", "74°", "74°"), ("75", "75°", "75°"), ("76", "76°", "76°"), ("77", "77°", "77°"), ("78", "78°", "78°"), ("79", "79°", "79°"), ("80", "80°", "80°"), ("81", "81°", "81°"), ("82", "82°", "82°"), ("83", "83°", "83°"), ("84", "84°", "84°"), ("85", "85°", "85°"), ("86", "86°", "86°"), ("87", "87°", "87°"), ("88", "88°", "88°"), ("89", "89°", "89°"), ("90", "90°", "90°"), ("91", "91°", "91°"), ("92", "92°", "92°"), ("93", "93°", "93°"), ("94", "94°", "94°"), ("95", "95°", "95°"), ("96", "96°", "96°"), ("97", "97°", "97°"), ("98", "98°", "98°"), ("99", "99°", "99°"), ("100", "100°", "100°"), ("101", "101°", "101°"), ("102", "102°", "102°"), ("103", "103°", "103°"), ("104", "104°", "104°"), ("105", "105°", "105°"), ("106", "106°", "106°"), ("107", "107°", "107°"), ("108", "108°", "108°"), ("109", "109°", "109°"), ("110", "110°", "110°"), ("111", "111°", "111°"), ("112", "112°", "112°"), ("113", "113°", "113°"), ("114", "114°", "114°"), ("115", "115°", "115°"), ("116", "116°", "116°"), ("117", "117°", "117°"), ("118", "118°", "118°"), ("119", "119°", "119°"), ("120", "120°", "120°")]),
    ("hdr_peak_brightness", &[("default", "1000", "1000"), ("400", "400", "400"), ("500", "500", "500"), ("600", "600", "600"), ("700", "700", "700"), ("800", "800", "800"), ("900", "900", "900"), ("1100", "1100", "1100"), ("1200", "1200", "1200"), ("1300", "1300", "1300"), ("1400", "1400", "1400"), ("1500", "1500", "1500"), ("1600", "1600", "1600"), ("1700", "1700", "1700"), ("1800", "1800", "1800"), ("1900", "1900", "1900"), ("2000", "2000", "2000"), ("2500", "2500", "2500"), ("3000", "3000", "3000"), ("4000", "4000", "4000")]),
    ("hdr_brightness", &[("default", "50", "50"), ("0", "0", "0"), ("5", "5", "5"), ("10", "10", "10"), ("15", "15", "15"), ("20", "20", "20"), ("25", "25", "25"), ("30", "30", "30"), ("35", "35", "35"), ("40", "40", "40"), ("45", "45", "45"), ("55", "55", "55"), ("60", "60", "60"), ("65", "65", "65"), ("70", "70", "70"), ("75", "75", "75"), ("80", "80", "80"), ("85", "85", "85"), ("90", "90", "90"), ("95", "95", "95"), ("100", "100", "100")]),
    ("hdr_black_level", &[("default", "50", "50"), ("0", "0", "0"), ("5", "5", "5"), ("10", "10", "10"), ("15", "15", "15"), ("20", "20", "20"), ("25", "25", "25"), ("30", "30", "30"), ("35", "35", "35"), ("40", "40", "40"), ("45", "45", "45"), ("55", "55", "55"), ("60", "60", "60"), ("65", "65", "65"), ("70", "70", "70"), ("75", "75", "75"), ("80", "80", "80"), ("85", "85", "85"), ("90", "90", "90"), ("95", "95", "95"), ("100", "100", "100")]),
];

const NEW: &[Item] = &[
    Item { key: "nr_intensity", section: 8, en: "Strength", ar: "القوة",
        desc_en: "How strongly DLSS 5 changes the picture. Lower keeps more of the original light. Applies at once.", desc_ar: "مقدار ما يغيّره DLSS 5 في الصورة. الأقل يُبقي إضاءة اللعبة الأصلية أكثر. يُطبَّق فورًا.",
        values: &[("default", "100%", "100%"), ("0%", "0%", "0%"), ("5%", "5%", "5%"), ("10%", "10%", "10%"), ("15%", "15%", "15%"), ("20%", "20%", "20%"), ("25%", "25%", "25%"), ("30%", "30%", "30%"), ("35%", "35%", "35%"), ("40%", "40%", "40%"), ("45%", "45%", "45%"), ("50%", "50%", "50%"), ("55%", "55%", "55%"), ("60%", "60%", "60%"), ("65%", "65%", "65%"), ("70%", "70%", "70%"), ("75%", "75%", "75%"), ("80%", "80%", "80%"), ("85%", "85%", "85%"), ("90%", "90%", "90%"), ("95%", "95%", "95%")] },
    Item { key: "nr_style", section: 8, en: "Style", ar: "الأسلوب",
        desc_en: "The look DLSS 5 gives the picture. Applies at once.", desc_ar: "المظهر الذي يعطيه DLSS 5 للصورة. يُطبَّق فورًا.",
        values: &[("default", "Standard", "قياسي"), ("natural", "Natural", "طبيعي"), ("cinematic", "Cinematic", "سينمائي"), ("3", "Style 3", "الأسلوب 3")] },
    Item { key: "nr_structure", section: 8, en: "Detail", ar: "التفاصيل",
        desc_en: "How much DLSS 5 works on fine detail: textures, edges and hair. Lower is softer. Applies at once.", desc_ar: "عمل DLSS 5 على التفاصيل الدقيقة: الخامات والحواف والشعر. الأقل أنعم. يُطبَّق فورًا.",
        values: &[("default", "100%", "100%"), ("0%", "0%", "0%"), ("5%", "5%", "5%"), ("10%", "10%", "10%"), ("15%", "15%", "15%"), ("20%", "20%", "20%"), ("25%", "25%", "25%"), ("30%", "30%", "30%"), ("35%", "35%", "35%"), ("40%", "40%", "40%"), ("45%", "45%", "45%"), ("50%", "50%", "50%"), ("55%", "55%", "55%"), ("60%", "60%", "60%"), ("65%", "65%", "65%"), ("70%", "70%", "70%"), ("75%", "75%", "75%"), ("80%", "80%", "80%"), ("85%", "85%", "85%"), ("90%", "90%", "90%"), ("95%", "95%", "95%")] },
    Item { key: "nr_skin", section: 8, en: "Skin detail", ar: "تفاصيل البشرة",
        desc_en: "Detail on characters' skin. Auto follows the model. Applies at once.", desc_ar: "تفاصيل بشرة الشخصيات. التلقائي يتبع النموذج. يُطبَّق فورًا.",
        values: &[("default", "Auto", "تلقائي"), ("0%", "0%", "0%"), ("5%", "5%", "5%"), ("10%", "10%", "10%"), ("15%", "15%", "15%"), ("20%", "20%", "20%"), ("25%", "25%", "25%"), ("30%", "30%", "30%"), ("35%", "35%", "35%"), ("40%", "40%", "40%"), ("45%", "45%", "45%"), ("50%", "50%", "50%"), ("55%", "55%", "55%"), ("60%", "60%", "60%"), ("65%", "65%", "65%"), ("70%", "70%", "70%"), ("75%", "75%", "75%"), ("80%", "80%", "80%"), ("85%", "85%", "85%"), ("90%", "90%", "90%"), ("95%", "95%", "95%"), ("100%", "100%", "100%")] },
    Item { key: "nr_tone", section: 8, en: "Local contrast", ar: "التباين الموضعي",
        desc_en: "How much DLSS 5 lightens and darkens parts of the picture. Applies at once.", desc_ar: "مقدار ما يفتّحه DLSS 5 ويغمّقه من أجزاء الصورة. يُطبَّق فورًا.",
        values: &[("default", "0%", "0%"), ("5%", "5%", "5%"), ("10%", "10%", "10%"), ("15%", "15%", "15%"), ("20%", "20%", "20%"), ("25%", "25%", "25%"), ("30%", "30%", "30%"), ("35%", "35%", "35%"), ("40%", "40%", "40%"), ("45%", "45%", "45%"), ("50%", "50%", "50%"), ("55%", "55%", "55%"), ("60%", "60%", "60%"), ("65%", "65%", "65%"), ("70%", "70%", "70%"), ("75%", "75%", "75%"), ("80%", "80%", "80%"), ("85%", "85%", "85%"), ("90%", "90%", "90%"), ("95%", "95%", "95%"), ("100%", "100%", "100%")] },
    Item { key: "nr_preset", section: 8, en: "Model", ar: "النموذج",
        desc_en: "Which of the DLSS 5 models works. One the file does not have goes back to Auto. Loads the model again.", desc_ar: "أي نماذج DLSS 5 يعمل. إن لم يكن النموذج في الملف يعود إلى التلقائي. يُحمَّل النموذج من جديد.",
        values: &[("default", "Auto", "تلقائي"), ("1", "A (first)", "A (الأول)"), ("2", "B (newer, faster)", "B (أحدث وأسرع)"), ("3", "3", "3")] },
    Item { key: "beer_rr", section: 4, en: "Max ray tracing", ar: "أقصى تتبع للأشعة",
        desc_en: "Sharper reflections on water, wet roads, glass and cars. Needs an RTX card, DLSS and Ray Reconstruction. Applies at the next start.", desc_ar: "انعكاسات أوضح على الماء والطرق المبتلة والزجاج والسيارات. يحتاج كرت RTX وDLSS وRay Reconstruction. يُطبَّق في التشغيل التالي.",
        values: &[("default", "Off", "إيقاف"), ("on", "On", "تشغيل")] },
    Item { key: "frame_warp", section: 1, en: "Reflex 2 Frame Warp", ar: "Reflex 2 Frame Warp",
        desc_en: "Experimental: turns the finished picture to your aim. NVIDIA RTX cards, with upscaling on. Applies at once.", desc_ar: "تجريبي: يدير الصورة الجاهزة مع حركة التصويب. لكروت NVIDIA RTX ومع تشغيل رفع الدقة. يُطبَّق فورًا.",
        values: &[("default", "Off", "إيقاف"), ("on", "On", "تشغيل")] },
    Item { key: "yellow_filter", section: 2, en: "Yellow tint", ar: "ميل الصورة إلى الأصفر",
        desc_en: "How much of the game's own yellow tint stays. 0% has none. Applies at once.", desc_ar: "ما يبقى من ميل ألوان اللعبة إلى الأصفر. 0% يزيله كله. يُطبَّق فورًا.",
        values: &[("default", "100%", "100%"), ("0%", "0%", "0%"), ("5%", "5%", "5%"), ("10%", "10%", "10%"), ("15%", "15%", "15%"), ("20%", "20%", "20%"), ("25%", "25%", "25%"), ("30%", "30%", "30%"), ("35%", "35%", "35%"), ("40%", "40%", "40%"), ("45%", "45%", "45%"), ("50%", "50%", "50%"), ("55%", "55%", "55%"), ("60%", "60%", "60%"), ("65%", "65%", "65%"), ("70%", "70%", "70%"), ("75%", "75%", "75%"), ("80%", "80%", "80%"), ("85%", "85%", "85%"), ("90%", "90%", "90%"), ("95%", "95%", "95%")] },
    Item { key: "hud_placement", section: 0, en: "HUD on wide screens", ar: "مكان الواجهة في الشاشات العريضة",
        desc_en: "On a picture wider than 16:9: the HUD and the menus in the middle, or at the screen's edges. Applies at the next start.", desc_ar: "في الصورة الأعرض من 16:9: الواجهة والقوائم في الوسط أو عند حواف الشاشة. يُطبَّق في التشغيل التالي.",
        values: &[("default", "In the middle", "في الوسط"), ("screen edges", "At the screen's edges", "عند حواف الشاشة")] },
    Item { key: "third_person_fov", section: 0, en: "Third-person FOV", ar: "زاوية الكاميرا من خلف اللاعب (FOV)",
        desc_en: "How wide the camera behind the player sees, on foot and in vehicles. The game's own is about 84. Leave it at Original with the Third-person FOV mod on. Applies at once.", desc_ar: "اتساع الكاميرا من خلف اللاعب، على القدمين وفي المركبات. زاوية اللعبة نحو 84. اتركه على «الأصلي» إذا شغّلت مود «اتساع الكاميرا». يُطبَّق فورًا.",
        values: &[("default", "Original", "الأصلي"), ("70", "70°", "70°"), ("71", "71°", "71°"), ("72", "72°", "72°"), ("73", "73°", "73°"), ("74", "74°", "74°"), ("75", "75°", "75°"), ("76", "76°", "76°"), ("77", "77°", "77°"), ("78", "78°", "78°"), ("79", "79°", "79°"), ("80", "80°", "80°"), ("81", "81°", "81°"), ("82", "82°", "82°"), ("83", "83°", "83°"), ("84", "84°", "84°"), ("85", "85°", "85°"), ("86", "86°", "86°"), ("87", "87°", "87°"), ("88", "88°", "88°"), ("89", "89°", "89°"), ("90", "90°", "90°"), ("91", "91°", "91°"), ("92", "92°", "92°"), ("93", "93°", "93°"), ("94", "94°", "94°"), ("95", "95°", "95°"), ("96", "96°", "96°"), ("97", "97°", "97°"), ("98", "98°", "98°"), ("99", "99°", "99°"), ("100", "100°", "100°"), ("101", "101°", "101°"), ("102", "102°", "102°"), ("103", "103°", "103°"), ("104", "104°", "104°"), ("105", "105°", "105°"), ("106", "106°", "106°"), ("107", "107°", "107°"), ("108", "108°", "108°"), ("109", "109°", "109°"), ("110", "110°", "110°"), ("111", "111°", "111°"), ("112", "112°", "112°"), ("113", "113°", "113°"), ("114", "114°", "114°"), ("115", "115°", "115°"), ("116", "116°", "116°"), ("117", "117°", "117°"), ("118", "118°", "118°"), ("119", "119°", "119°"), ("120", "120°", "120°")] },
    Item { key: "panel_opacity", section: 10, en: "F9 panel opacity", ar: "عتامة لوحة F9",
        desc_en: "Lower shows more of the game behind the F9 panel. Applies at once.", desc_ar: "الأقل يُظهر اللعبة أكثر خلف لوحة F9. يُطبَّق فورًا.",
        values: &[("default", "80%", "80%"), ("30%", "30%", "30%"), ("50%", "50%", "50%"), ("65%", "65%", "65%"), ("90%", "90%", "90%"), ("100%", "100%", "100%")] },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_option_is_once_and_starts_at_the_original() {
        let items: &[Item] = &ENGINE5_ITEMS;
        assert_eq!(items.len(), ENGINE_ITEMS.len() - GONE.len() + NEW.len());
        for (n, i) in items.iter().enumerate() {
            assert!(!items[..n].iter().any(|b| b.key == i.key), "{} twice", i.key);
            assert!(i.section < 11, "{}", i.key);
            assert_eq!(i.values[0].0, "default", "{}", i.key);
            for (n, v) in i.values.iter().enumerate() {
                assert!(!i.values[..n].iter().any(|b| b.0 == v.0), "{} has {} twice", i.key, v.0);
            }
        }
        for key in GONE.iter().chain(VALUES.iter().map(|v| &v.0)).chain(RENAMED.iter().map(|r| &r.0)) {
            assert!(ENGINE_ITEMS.iter().any(|i| i.key == *key), "{key}");
        }
        assert!(RENAMED.iter().all(|r| NEW.iter().any(|n| n.key == r.1)));
    }
}
