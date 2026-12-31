//! The engine's in-game menu (F10) on Sunline's graphics pages: one option, its short text, and the engine's
//! settings.ini, which Sunline writes the choices into (`key = value`, `default` the game's own) and reads back
//! when F10 changed it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    ("frame_generator", "DLSS for RTX cards, FSR (2x) for any card (after restarting the game).", "DLSS لكروت RTX، وFSR ‏(2x) لأي كرت (بعد إعادة تشغيل اللعبة)."),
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

#[derive(Clone, Copy)]
pub struct Item {
    pub key: &'static str,
    pub section: u8,
    pub en: &'static str,
    pub ar: &'static str,
    pub desc_en: &'static str,
    pub desc_ar: &'static str,
    /// (value in settings.ini, English, Arabic); the first is `default`.
    pub values: &'static [(&'static str, &'static str, &'static str)],
}

/// The engines' data folder, `%LOCALAPPDATA%\\vodka\\data`: saves and settings (given to them by LARP_DATA_DIR).
pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("vodka").join("data")
}

/// The engine's settings file in a data folder: `<data>\\7952987A\\settings.ini`.
pub fn file(data: &Path) -> PathBuf {
    data.join("7952987A").join("settings.ini")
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

/// What F10 changed in an engine's settings file since Sunline wrote it at Play, or read it last: both are kept in a
/// copy beside it.
pub fn changed(file: &Path, items: &[Item]) -> BTreeMap<String, String> {
    let ours = file.with_file_name(OURS);
    let (Ok(text), Ok(before)) = (std::fs::read_to_string(file), std::fs::read_to_string(&ours)) else { return BTreeMap::new() };
    let before = read(&before, items);
    let new: BTreeMap<_, _> = read(&text, items).into_iter().filter(|(k, v)| before.get(k) != Some(v)).collect();
    if !new.is_empty() {
        let _ = std::fs::write(ours, text);
    }
    new
}

/// The settings file as Sunline last knew it ([`changed`]).
pub const OURS: &str = "sunline-settings.txt";

/// `key = value` lines of a settings.ini, keys of ours only. Values our lists do not have are kept as they are: the
/// engine knows more of them.
pub fn read(text: &str, items: &[Item]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some((k, v)) = line.split_once('=') {
            let (k, v) = (k.trim(), v.trim());
            if let Some(item) = items.iter().find(|i| i.key == k) {
                let original = !item.values.iter().any(|x| x.0.eq_ignore_ascii_case(v)) && ORIGINAL.iter().any(|(key, o)| *key == k && o.eq_ignore_ascii_case(v));
                out.insert(k.to_owned(), if original { "default" } else { v }.to_owned());
            }
        }
    }
    out
}

/// `text` with every option of ours set to `chosen`'s value: a line that has the key is
/// changed in place (its comments kept), a missing key is added at the end.
pub fn write(text: &str, chosen: &BTreeMap<String, String>, items: &[Item]) -> String {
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
        let out = write(text, &chosen, crate::engine_settings::ENGINE_ITEMS);
        assert!(out.contains("upscaler = dlss"));
        assert!(out.contains("reflex = default"));
        assert!(out.contains("pipeline_cache_dir = D:\\x"));
        assert!(out.contains("; c"));
        assert!(out.contains("tree_quality = default"));
        let back = read(&out, crate::engine_settings::ENGINE_ITEMS);
        assert_eq!(back.get("upscaler").map(String::as_str), Some("dlss"));
        assert_eq!(back.get("reflex").map(String::as_str), Some("default"));
    }

    #[test]
    fn an_original_value_chosen_in_the_game_is_ours_again() {
        let items = crate::engine_settings::ENGINE_ITEMS;
        let read = read("texture_sharpness = sharp\r\npanel_position = top-left\r\noverlay_opacity = 45%\r\nanisotropic_filtering = on\r\n", items);
        assert_eq!(read.get("texture_sharpness").map(String::as_str), Some("default"));
        assert_eq!(read.get("panel_position").map(String::as_str), Some("default"));
        assert_eq!(read.get("anisotropic_filtering").map(String::as_str), Some("on"));
        assert_eq!(read.get("overlay_opacity").map(String::as_str), Some("45%"));
        for (key, original) in ORIGINAL {
            let item = items.iter().find(|i| i.key == *key).unwrap_or_else(|| panic!("{key}"));
            assert!(!item.values.iter().any(|v| v.0 == *original), "{key} has {original} already");
        }
    }

    #[test]
    fn only_what_f10_changed_is_taken_and_once() {
        let items = crate::engine_settings::ENGINE_ITEMS;
        let dir = std::env::temp_dir().join(format!("sunline-f10-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.ini");
        std::fs::write(&file, "upscaler = dlss\r\nframe_rate = 60\r\n").unwrap();
        // Nothing of Sunline's to compare with: nothing is taken for the player's.
        assert!(changed(&file, items).is_empty());
        std::fs::copy(&file, dir.join(OURS)).unwrap();
        std::fs::write(&file, "upscaler = dlss\r\nframe_rate = 83\r\n").unwrap();
        assert_eq!(changed(&file, items).into_iter().collect::<Vec<_>>(), [("frame_rate".to_owned(), "83".to_owned())]);
        assert!(changed(&file, items).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_item_has_a_section_and_default_first() {
        for i in crate::engine_settings::ENGINE_ITEMS {
            assert!(i.section < 11, "{}", i.key);
            assert_eq!(i.values[0].0, "default", "{}", i.key);
        }
    }
}
