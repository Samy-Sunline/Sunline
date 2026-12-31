//! The graphics page: the ready sets and what most players change (Quick), or every setting of the engine (the ones F10
//! has) in tabs, with what the one pointed at does beside them. A choice that is not the original is filled, the
//! original only outlined.

use super::*;
use egui::{pos2, vec2, Align2, FontId, Id, Rect, Sense};

pub(crate) const WELL: Color32 = Color32::from_rgb(23, 16, 31);
pub(crate) const EDGE: Color32 = Color32::from_rgb(48, 35, 63);
pub(crate) const EMBER: Color32 = Color32::from_rgb(122, 61, 94);
pub(crate) const SUN: Color32 = Color32::from_rgb(255, 207, 154);
const DUSK: Color32 = Color32::from_rgb(181, 138, 166);
pub(crate) const PALE: Color32 = Color32::from_rgb(203, 187, 224);
pub(crate) const RAISED: Color32 = Color32::from_rgb(53, 40, 74);
pub(crate) const POINTED: Color32 = Color32::from_rgb(43, 31, 60);
pub(crate) const WARNING: Color32 = Color32::from_rgb(255, 190, 90);

/// (value, English, Arabic), as in [`f10::Item::values`].
pub(crate) type Choice = (&'static str, &'static str, &'static str);

/// What the page keeps while Sunline is open.
#[derive(Default)]
pub(crate) struct View {
    pub(crate) all: bool,
    /// The open tab of All settings; [`TABS`]`.len()` is what the player changed.
    pub(crate) tab: usize,
    find: String,
    /// The option whose text is beside the list ("#5": a section of the Quality tab).
    look: String,
    /// The option under the mouse now, for the bar below.
    pointed: String,
    /// The section open in the Quality tab, and its distances by kind.
    open: Option<usize>,
    kinds: bool,
    /// The choices before the last change, and whether the press that made it still goes on (a slider being moved).
    pub(crate) undo: Option<Box<Settings>>,
    held: bool,
}

/// The tabs of All settings and the sections in each.
const TABS: [(&str, &str, &[usize]); 7] = [
    ("Picture", "الصورة", &[0, 3]),
    ("Smoothness", "السلاسة", &[1]),
    ("DLSS 5", "DLSS 5", &[2]),
    ("Quality", "جودة الرسوم", &[5, 6, 7, 8, 9, 10]),
    ("Colours and effects", "الألوان والمؤثرات", &[4]),
    ("In the game", "داخل اللعبة", &[11]),
    ("Advanced", "متقدم", &[12]),
];
const QUALITY: usize = 3;

const SECTIONS: [(&str, &str); 13] = [
    ("Picture", "الصورة"),
    ("Smoothness", "السلاسة"),
    ("DLSS 5", "DLSS 5"),
    ("HDR", "HDR"),
    ("Colours and effects", "الألوان والمؤثرات"),
    ("Shadows", "الظلال"),
    ("Lighting and reflections", "الإضاءة والانعكاسات"),
    ("Textures", "الخامات"),
    ("View distance", "مسافة الرؤية"),
    ("Water", "الماء"),
    ("World and people", "العالم والناس"),
    ("In the game", "داخل اللعبة"),
    ("Advanced", "متقدم"),
];

/// The sections of the Quality tab: each has one choice for all of it, or its main option where it has no levels.
const GROUPS: [(usize, Icon, Option<&str>); 6] = [
    (5, Icon::Contrast, None),
    (6, Icon::Bulb, None),
    (7, Icon::Puzzle, Some("texture_detail")),
    (8, Icon::Target, Some("draw_scale")),
    (9, Icon::Drop, None),
    (10, Icon::People, None),
];
const LEVELS: [Choice; 5] = [("default", "Original", "الأصلي"), ("low", "Low", "منخفض"), ("medium", "Medium", "متوسط"), ("high", "High", "عالٍ"), ("ultra", "Ultra", "أقصى")];

/// The game's own options that nothing in the game reads: not offered.
const DEAD_OPTIONS: [&str; 4] = ["desired_fps", "graphics_quality_preset", "texture_quality", "sharpen_intensity"];

/// What an option weighs on, where that is known.
const WEIGHS: [(&str, &str, &str); 9] = [
    ("draw_scale", "Processor and card", "المعالج والكرت"),
    ("crowd_density", "Processor", "المعالج"),
    ("traffic_density", "Processor", "المعالج"),
    ("texture_detail", "Card memory", "ذاكرة الكرت"),
    ("hair_gpu_memory_budget", "Card memory", "ذاكرة الكرت"),
    ("neural_rendering", "Card", "الكرت"),
    ("ray_tracing", "Card", "الكرت"),
    ("full_reflections", "Card", "الكرت"),
    ("upscaler", "Eases the card", "يخفف عن الكرت"),
];

type Own = (&'static str, usize, (&'static str, &'static str), (&'static str, &'static str));

/// Sunline's own options among the engine's: the section, the name and the text of each.
const OWN: [Own; 11] = [
    ("ray_tracing", 0, ("Ray tracing (RT)", "تتبع الأشعة (RT)"), ("More lifelike light, shadows and reflections, at fewer frames.", "إضاءة وظلال وانعكاسات أقرب للواقع، لكن بإطارات أقل.")),
    ("amd_water", 0, ("Sea fix (AMD)", "إصلاح البحر (AMD)"), ("Removes the black squares in the sea on AMD cards. The shaders are built again once.", "يزيل المربعات السوداء من البحر على كروت AMD. تُبنى الشيدرز من جديد مرة واحدة.")),
    ("vsync", 1, ("VSync", "المزامنة الرأسية (VSync)"), ("Shows whole frames in step with the screen: no tearing, a little more input delay.", "تعرض الإطارات كاملة مع تحديث الشاشة: بلا تقطّع في الصورة، مع تأخير بسيط في الاستجابة.")),
    (F9_LOOK, 11, ("F9 panel", "لوحة F9"), ("Sunline's line is one small line in the top left corner that does not cover the picture. Original is the engine's own panels. Applies at the next start.", "سطر Sunline سطر صغير في أعلى يسار الشاشة لا يغطي الصورة. الأصلية هي لوحات المحرك نفسه. يُطبَّق في التشغيل التالي.")),
    (LINE_SHOWS, 11, ("What the line shows", "ما يظهر في السطر"), ("Press one to show or hide it; at least one stays. FG shows while frame generation is on. Applies at the next start.", "اضغط أيًا منها لإظهاره أو إخفائه، ويبقى واحد على الأقل. يظهر FG عند تشغيل توليد الإطارات. يُطبَّق في التشغيل التالي.")),
    ("f9_start", 11, ("Performance panel (F9) from the start", "لوحة الأداء (F9) من البداية"), ("The panel shows without pressing F9.", "تظهر اللوحة دون الضغط على F9.")),
    ("overlay_arabic", 11, ("", "قائمتا F10 وF9 بالعربية"), ("", "الإعدادات ولوحة الأداء داخل اللعبة بالعربية.")),
    (CONSOLE, 12, ("Console", "نسخة الجهاز"), ("Which Xbox the game takes itself for. Series X has more detail; Series S is lighter. Applies at the next start.", "جهاز Xbox الذي تظن اللعبة أنها تعمل عليه. Series X بتفاصيل أكثر، وSeries S أخف. يُطبَّق في التشغيل التالي.")),
    (MFG, 12, ("MFG Unlocker", "MFG Unlocker"), ("Someone else's mod that lets RTX 20 and 30 make DLSS frames, and RTX 40 more than 2x. By itself: only when they are chosen. NVIDIA does not support it: choose Off if the picture breaks.", "تعديل من طرف ثالث يتيح لكروت RTX 20 و30 توليد إطارات DLSS، ولكروت RTX 40 أكثر من 2x. تلقائي: يعمل عند اختيارها فقط. لا تدعمه NVIDIA: اختر «إيقاف» إذا فسدت الصورة.")),
    ("engine", 12, ("Sunline Engine", "Sunline Engine"), ("5.0 is the main one. Both have the same saves, settings and mods, and each builds its own shaders once.", "5.0 هو الرئيسي. لهما ملفات الحفظ والإعدادات والمودات نفسها، ويبني كل منهما شيدرز خاصة به مرة واحدة.")),
    ("native", 12, ("Native (trial)", "Native (تجريبي)"), ("A newer way of drawing by the same engine. The shaders of the usual one stay as they are.", "طريقة رسم أحدث من المحرك نفسه. تبقى شيدرز الطريقة العادية كما هي.")),
];

const F9_LOOK: &str = "f9_look";
const LINE_SHOWS: &str = "line_shows";

/// The figures of Sunline's line in the game, in its order: what the engine calls each, its label there, what it is, and
/// one to show here.
pub(crate) const LINE: [(&str, &str, (&str, &str), &str); 6] = [
    ("fps", "FPS", ("The game's own frames", "الإطارات الحقيقية"), "60"),
    ("fg", "FG", ("Frames with the generated ones", "الإطارات مع التوليد"), "118"),
    ("vram", "V", ("The card's memory in use", "المستخدم من ذاكرة الكرت"), "8.4G"),
    ("ram", "R", ("The PC's RAM in use", "المستخدم من الرام"), "9.4G"),
    ("cpu", "CPU", ("How busy the processor is", "استخدام المعالج"), "55%"),
    ("gpu", "GPU", ("How busy the card is", "استخدام الكرت"), "97%"),
];

pub(crate) fn line_all() -> String {
    LINE.map(|i| i.0).join(",")
}

/// What the line shows after one of its figures is pressed; the last one stays.
fn line_pressed(shows: &str, key: &str) -> String {
    let on = |k: &str| shows.split(',').any(|s| s == k);
    let new = LINE.iter().map(|i| i.0).filter(|k| on(k) != (*k == key)).collect::<Vec<_>>().join(",");
    if new.is_empty() { key.to_owned() } else { new }
}

/// The section of an engine's option.
fn section(i: &f10::Item) -> usize {
    match i.key {
        "frame_rate" | "reflex" | "anti_lag" | "sync_interval" => 1,
        "first_person" | "first_person_fov" | "third_person_fov" => 11,
        "scaling_mode" | "taa" => 0,
        "texture_detail" => 7,
        "draw_scale" | "lod_scale" | "grass_lod" | "small_cull_threshold" | "imposter_quality" | "vehicle_lod_bias" | "vehicle_hd_count" => 8,
        k if k.starts_with("water_") => 9,
        _ => match i.section {
            8 => 2,
            9 => 3,
            2 => 4,
            3 => 5,
            4 => 6,
            5 => 7,
            6 => 10,
            10 => 11,
            s @ (0 | 1) => s as usize,
            _ => 12,
        },
    }
}

/// The first number in a choice's name.
fn number(name: &str) -> Option<f32> {
    let from = name.find(|c: char| c.is_ascii_digit())?;
    let from = if name[..from].ends_with('-') { from - 1 } else { from };
    let rest = &name[from..];
    rest[..rest.char_indices().find(|(i, c)| *i > 0 && !c.is_ascii_digit() && *c != '.').map_or(rest.len(), |(i, _)| i)].parse().ok()
}

/// The number the original stands for, where it has one: "60 (Original)", "Original (70%)".
fn original(key: &str, values: &[Choice]) -> Option<f32> {
    number(values.first()?.1).or(matches!(key, "draw_scale" | "crowd_density" | "traffic_density").then_some(100.0))
}

/// Whether a value is another than the original, by whatever name the original was written.
fn differs(key: &str, values: &[Choice], now: &str) -> bool {
    let name = |v: &str| values.iter().find(|c| c.0 == v).map(|c| c.1);
    now != "default" && name(now) != name("default") && (number(now).is_none() || number(now) != original(key, values))
}

/// Whether a choice's name is a number and nothing else.
fn numeric(name: &str) -> bool {
    name.trim_end_matches(['%', '°']).parse::<f32>().is_ok()
}

/// The choices of an option that is a number, from low to high, as its slider goes; `None` when they are not numbers
/// or few enough for buttons.
fn steps(key: &str, values: &[Choice]) -> Option<Vec<Choice>> {
    if values.len() <= 6 || !values[1..].iter().all(|v| numeric(v.1)) {
        return None;
    }
    let base = original(key, values);
    let mut all: Vec<(f32, Choice)> = values[1..].iter().filter(|v| number(v.1) != base).map(|v| (number(v.1).unwrap_or_default(), *v)).collect();
    all.extend(base.map(|n| (n, values[0])));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(all.into_iter().map(|(_, v)| v).collect())
}

impl App {
    /// The page: [`Self::header`], then Quick or All settings in the height that is left.
    pub(crate) fn game_card(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        self.adopt_f10();
        self.s.track_custom();
        let before = self.s.clone();
        let pointed = std::mem::take(&mut self.view.pointed);
        let bottom = ui.max_rect().bottom();
        // On a very wide window the page stays together, in the middle.
        let side = ((ui.available_width() - 1240.0) / 2.0).max(0.0);
        egui::Frame::none().inner_margin(egui::Margin::symmetric(side, 0.0)).show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.header(ui, &l);
                ui.add_space(12.0);
                if running {
                    ui.label(RichText::new(words(ui, &l, "The game is running: change these from F10 inside the game. Here they unlock when the game closes.", "اللعبة تعمل الآن: غيّر الإعدادات من قائمة F10 داخل اللعبة، وستُتاح هنا بعد إغلاقها.")).color(Color32::from_rgb(230, 200, 120)));
                    ui.add_space(10.0);
                }
                ui.add_enabled_ui(!running, |ui| {
                    self.dlss5_warning(ui);
                    if self.view.all {
                        self.all_options(ui, &l, bottom);
                    } else {
                        self.quick_options(ui, &l, bottom);
                    }
                });
            });
        });
        if self.view.pointed != pointed {
            ui.ctx().request_repaint();
        }
        self.remember(ui, before);
    }

    /// Keeps the choices as they were before a change of this frame, for Undo: a slider's whole move is one change.
    fn remember(&mut self, ui: &egui::Ui, before: Settings) {
        let same = |a: &Settings, b: &Settings| a.engine_game == b.engine_game && a.game == b.game && a.rtx == b.rtx && a.vsync == b.vsync && a.preset == b.preset && (a.f9_start, a.f9_line, &a.line_shows) == (b.f9_start, b.f9_line, &b.line_shows);
        if before.engine4 == self.s.engine4 && !same(&before, &self.s) && !self.view.held {
            self.view.undo = Some(Box::new(before));
            self.view.held = true;
        }
        self.view.held &= ui.input(|i| i.pointer.any_down());
    }

    /// The title, the PC or the search, and the choice between Quick and All settings.
    fn header(&mut self, ui: &mut egui::Ui, l: &str) {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        let title = put(ui, l, line, tr(l, "Graphics", "الرسوم والأداء"), strong(26.0), TEXT);
        let names = [tr(l, "Quick", "سريعة"), tr(l, "All settings", "كل الإعدادات")];
        let (both, pressed) = views(ui, l, line, 32.0, &names, self.view.all as usize);
        if let Some(i) = pressed {
            self.view.all = i == 1;
            self.view.look.clear();
        }
        let middle = part(l, line, title + 18.0, (line.width() - both - 16.0).max(title + 18.0));
        if self.view.all {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(middle.shrink2(vec2(0.0, 3.0))));
            let button = (!self.view.find.is_empty()).then(|| tr(l, "Clear", "مسح"));
            let (typed, clear) = field(&mut child, l, &mut self.view.find, tr(l, "Search every setting", "ابحث في كل الإعدادات"), button);
            if clear {
                self.view.find.clear();
            }
            if clear || typed.changed() {
                self.view.look.clear();
            }
        } else if middle.width() > 250.0 {
            put(ui, l, middle.translate(vec2(0.0, 4.0)), hardware_line(l), plain(13.0), QUIET);
        }
    }

    /// Quick: the ready sets, and under them what most players change, in two columns whose lines are level.
    fn quick_options(&mut self, ui: &mut egui::Ui, l: &str, bottom: f32) {
        self.presets(ui, l);
        ui.add_space(12.0);
        type Group = (Icon, &'static str, &'static str, Vec<&'static str>);
        let fits = |icon, en, ar, keys: &[&'static str]| -> Group { (icon, en, ar, keys.iter().copied().filter(|k| self.fits(k)).collect()) };
        let picture = fits(Icon::Screen, "Picture", "الصورة", &["resolution", "upscaler", "upscaler_mode", "ray_tracing", "amd_water"]);
        let smooth = fits(Icon::Gauge, "Smoothness", "السلاسة", &["frame_generation", "frame_generator", "frame_rate", "vsync", "reflex", "anti_lag"]);
        let dlss5 = fits(Icon::Bolt, "DLSS 5", "DLSS 5", &["neural_rendering", "neural_rendering_scale", "neural_rendering_strength", "nr_intensity"]);
        let lighter = fits(Icon::Download, "Lighter on the PC", "تخفيف الحمل على الجهاز", &["texture_detail", "draw_scale", "crowd_density", "traffic_density"]);
        let engine = fits(Icon::Chip, "Engine", "المحرك", &["engine", "native"]);
        let keys: Group = (Icon::Chip, "", "", vec![]); // the game's keys, without a title
        let two = ui.available_width() >= 760.0;
        let columns = match (two, dlss5.3.is_empty()) {
            (false, _) => vec![vec![picture, smooth, dlss5, lighter, engine, keys]],
            (true, true) => vec![vec![picture, engine, keys], vec![smooth, lighter]],
            (true, false) => vec![vec![picture, dlss5, engine], vec![smooth, lighter, keys]],
        };
        let missing = !self.s.build_current();
        // Every line of both columns has one height, from what is left of the window.
        let lines = columns.iter().map(|c| c.iter().filter(|g| !(g.3.is_empty() && g.1 == "DLSS 5")).map(|g| 1 + g.3.len() + (g.1 == "Engine" && missing) as usize).sum::<usize>()).max().unwrap_or(1) as f32;
        let tall = if two { ((bottom - ui.cursor().top() - 26.0) / lines).clamp(36.0, 46.0) } else { 40.0 };
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), lines * tall + 24.0), Sense::hover());
        let each = (area.width() - 10.0 * (columns.len() - 1) as f32) / columns.len() as f32;
        for (i, column) in columns.into_iter().enumerate() {
            let card = part(l, area, i as f32 * (each + 10.0), i as f32 * (each + 10.0) + each);
            ui.painter().rect_filled(card, 14.0, SUNSET_PANEL);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(16.0, 11.0))).layout(egui::Layout::top_down(egui::Align::Min)));
            let mut first = true;
            for (icon, en, ar, options) in column {
                if options.is_empty() && !en.is_empty() {
                    continue;
                }
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
                if !std::mem::take(&mut first) {
                    ui.painter().hline(card.x_range(), head.top(), Stroke::new(1.0_f32, EDGE));
                }
                if en.is_empty() {
                    self.keys(&ui, l, head);
                    continue;
                }
                draw_icon(ui.painter(), pos2(part(l, head, 10.0, 10.0).left(), head.center().y), icon, Color32::from_rgb(255, 201, 172));
                put(&ui, l, part(l, head, 28.0, head.width()), tr(l, en, ar), strong(14.5), Color32::from_rgb(255, 201, 172));
                for key in options {
                    let line = self.option(&mut ui, l, key, tall, None);
                    if key == "native" && self.s.native {
                        let (en, ar) = if self.s.engine4 { ("First start: several minutes", "أول تشغيل: عدة دقائق") } else { ("First start: 10 minutes or more, 10 GB", "أول تشغيل: 10 دقائق أو أكثر، و10GB") };
                        put(&ui, l, line, tr(l, en, ar), plain(13.0), WARNING);
                    }
                }
                if en == "Engine" && missing {
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
                    put(&ui, l, line, tr(l, "Its files are missing: download Sunline again", "ملفاته غير موجودة: نزّل Sunline من جديد"), plain(13.0), WARNING);
                }
            }
        }
    }

    /// The keys of the game's menus.
    fn keys(&self, ui: &egui::Ui, l: &str, line: Rect) {
        let on = |id: &str| self.s.mods_on.get(id).copied().unwrap_or(false);
        let mut keys = vec![("F10", "Settings", "الإعدادات"), ("F9", "Stats", "الأداء"), if on(mods::GOALS) { ("F7", "Achievements", "الإنجازات") } else { ("F7", "First person", "الشخص الأول") }];
        if on(mods::CHEATS) {
            keys.push(("F4", "Cheats", "الغش"));
        }
        key_caps(ui, l, line, &keys);
    }

    /// The ready sets, from the lightest to the heaviest, and the player's own: the one that is on has its sun lit.
    fn presets(&mut self, ui: &mut egui::Ui, l: &str) {
        let best = Preset::for_this_pc_ready();
        let small = ui.available_width() < 760.0;
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), if small { 60.0 } else { 88.0 }), Sense::hover());
        let each = (line.width() - 40.0) / 5.0;
        for i in 0..5 {
            let preset = Preset::ALL.get(i).copied();
            let rect = part(l, line, i as f32 * (each + 10.0), i as f32 * (each + 10.0) + each);
            let on = self.s.preset == preset;
            // No choices of the player's own yet: nothing to go back to.
            let there = on || preset.is_some() || self.s.custom.is_some();
            let (name, about, text) = match preset {
                Some(p) => {
                    let (en, ar, den, dar) = p.text();
                    (tr(l, en, ar), if best == preset { ("★ For this PC", "★ لجهازك") } else { p.short() }, (den, dar))
                }
                None => (tr(l, "My own", "إعداداتي"), ("What you set", "ما ضبطته أنت"), ("Your own choices: kept while you try a ready one.", "اختياراتك أنت: تبقى محفوظة وأنت تجرّب وضعًا جاهزًا.")),
            };
            let response = ui.interact(rect, Id::new(("preset", i)), if there { Sense::click() } else { Sense::hover() }).on_hover_ui(|ui| tip(ui, l, tr_wrap(l, text.0, text.1, 70)));
            let sky = shade(ui.ctx(), match (on, l == "ar") { (true, true) => "sky lit rtl", (true, false) => "sky lit", (false, true) => "sky rtl", _ => "sky" }, [320, 176], |u, v| {
                let air = if v < 0.64 {
                    let day = if on { [(43, 22, 64), (109, 42, 102), (201, 82, 124)] } else { [(33, 22, 47), (53, 33, 74), (77, 43, 90)] };
                    mix(day, v / 0.64)
                } else {
                    let sea = if on { [(138, 58, 108), (90, 40, 86), (43, 22, 64)] } else { [(58, 35, 73), (45, 28, 60), (33, 22, 47)] };
                    mix(sea, (v - 0.64) / 0.36)
                };
                // It fades into the card on the side of the words.
                let from_words = if l == "ar" { 1.0 - u } else { u };
                SUNSET_PANEL.lerp_to_gamma(air, ((from_words - 0.38) / 0.48).clamp(0.0, 1.0))
            });
            egui::Image::new((sky.id(), rect.size())).rounding(14.0).paint_at(ui, rect);
            let horizon = rect.top() + rect.height() * 0.64;
            let (r, edge) = if small { (11.0, 9.0) } else { (21.0, 18.0) };
            let x = part(l, rect, rect.width() - edge - r, rect.width() - edge - r).left();
            let up = [0.26, 0.55, 0.86, 1.17, 0.71][i];
            sun(ui, Rect::from_min_max(rect.min, pos2(rect.right(), horizon)), pos2(x, horizon - 2.0 * r * up + r), r, on, preset.is_none());
            for (n, (down, half)) in [(0.12, 0.86), (0.27, 0.52)].into_iter().enumerate() {
                let y = horizon + down * rect.height() * 0.6;
                ui.painter().rect_filled(Rect::from_center_size(pos2(x, y), vec2(2.0 * r * half, 2.0)), 1.0, (if on { SUN } else { DUSK }).gamma_multiply(if n == 0 { 0.8 } else { 0.6 }));
            }
            // (The first one's sun is low enough for a long name.)
            let words = part(l, rect, if small { 10.0 } else { 14.0 }, rect.width() - if small && i > 0 { 34.0 } else { 6.0 });
            let color = if there { TEXT } else { QUIET };
            if small {
                put(ui, l, words, name, strong(14.5), color);
            } else {
                put(ui, l, part(l, words, 0.0, words.width() - if i > 0 { 58.0 } else { 0.0 }).translate(vec2(0.0, -11.0)), name, strong(16.0), color);
                put(ui, l, words.translate(vec2(0.0, 13.0)), tr(l, about.0, about.1), plain(13.0), if about.0.starts_with('★') { SUNSET_PEACH } else { Color32::from_rgb(205, 195, 217) });
            }
            if on || (there && response.hovered() && ui.is_enabled()) {
                ui.painter().rect_stroke(rect, 14.0, Stroke::new(1.0_f32, if on { SUNSET_ACTION } else { Color32::from_rgb(112, 92, 134) }));
            }
            if there && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                match preset {
                    Some(p) => self.s.apply_preset(p),
                    None => {
                        if let Some(own) = self.s.custom.clone() {
                            self.s.use_profile(own);
                        }
                    }
                }
            }
        }
    }

    /// All settings: the tabs, the open one's options, and what the one pointed at does beside them.
    fn all_options(&mut self, ui: &mut egui::Ui, l: &str, bottom: f32) {
        let changed: Vec<&'static str> = (0..SECTIONS.len()).flat_map(|s| self.keys_of(s)).filter(|k| self.changed(k)).collect();
        self.tabs(ui, l, changed.len());
        ui.add_space(12.0);
        let height = (bottom - ui.cursor().top() - 2.0).max(220.0);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let beside = if area.width() >= 760.0 { 258.0 } else { 0.0 };
        let card = part(l, area, 0.0, area.width() - beside);
        ui.painter().rect_filled(card, 14.0, SUNSET_PANEL);
        let find = search_text(&self.view.find);
        let listed: Option<Vec<&'static str>> = if !find.is_empty() {
            Some((0..SECTIONS.len()).flat_map(|s| self.keys_of(s).into_iter().map(move |k| (s, k))).filter(|(s, k)| {
                let (en, ar) = self.name(k);
                [en, ar, k, SECTIONS[*s].0, SECTIONS[*s].1].iter().any(|t| search_text(t).contains(&find))
            }).map(|(_, k)| k).collect())
        } else {
            (self.view.tab == TABS.len()).then_some(changed)
        };
        let room = height - 12.0;
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(0.0, 6.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        inside.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(("options", self.view.tab, find.is_empty())).auto_shrink([false, false]).show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if listed.is_none() && self.view.tab == QUALITY {
                self.groups(ui, l, room);
                return;
            }
            let named = listed.is_some();
            let keys = listed.unwrap_or_else(|| TABS[self.view.tab.min(TABS.len() - 1)].2.iter().flat_map(|s| self.keys_of(*s)).collect());
            if keys.is_empty() {
                ui.add_space(14.0);
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                let text = if find.is_empty() { tr(l, "Every setting is the game's own.", "كل الإعدادات كما هي في اللعبة.") } else { tr(l, "No setting has that name.", "لا يوجد إعداد بهذا الاسم.") };
                put(ui, l, line.shrink2(vec2(16.0, 0.0)), text, plain(14.5), QUIET);
            }
            let tall = (room / keys.len().max(1) as f32).clamp(42.0, 50.0);
            for key in keys {
                self.option(ui, l, key, tall, Some(Listed { indent: 0.0, named }));
            }
        });
        if beside > 0.0 && !self.view.look.is_empty() {
            self.beside(ui, l, part(l, area, area.width() - beside + 10.0, area.width()));
        }
    }

    /// The tabs of All settings, with what the player changed at the far end.
    fn tabs(&mut self, ui: &mut egui::Ui, l: &str, changed: usize) {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.bottom(), Stroke::new(1.0_f32, EDGE));
        let small = line.width() < 760.0;
        let shown: Vec<usize> = (0..TABS.len()).filter(|t| TABS[*t].2.iter().any(|s| !self.keys_of(*s).is_empty())).collect();
        let name = |t: usize| match t {
            4 if small => tr(l, "Colours", "الألوان"),
            t if t == TABS.len() => tr(l, "Changed", "ما غيّرته"),
            t => tr(l, TABS[t].0, TABS[t].1),
        };
        let wide = |t: usize| width(ui, &name(t), strong(14.5));
        let count = if changed > 0 { 30.0 } else { 0.0 };
        let last = wide(TABS.len()) + count;
        let gap = ((line.width() - last - shown.iter().map(|t| wide(*t)).sum::<f32>()) / shown.len() as f32).clamp(8.0, 26.0);
        let mut at = 0.0;
        let mut places: Vec<(usize, f32, f32)> = shown.iter().map(|t| { let x = at; at += wide(*t) + gap; (*t, x, at - gap) }).collect();
        places.push((TABS.len(), line.width() - last, line.width()));
        for (t, from, to) in places {
            let cell = part(l, line, from, to);
            let on = self.view.tab == t && self.view.find.is_empty();
            let response = ui.interact(cell.expand2(vec2(gap.min(12.0) / 2.0, 0.0)), Id::new(("tab", t)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let color = if on || (response.hovered() && ui.is_enabled()) { TEXT } else { Color32::from_rgb(179, 167, 194) };
            put(ui, l, cell.expand2(vec2(2.0, 0.0)).translate(vec2(if l == "ar" { -2.0 } else { 2.0 }, 0.0)), name(t), if on { strong(14.5) } else { plain(14.5) }, color);
            if t == TABS.len() && changed > 0 {
                let badge = Rect::from_center_size(part(l, cell, cell.width() - 12.0, cell.width() - 12.0).center(), vec2(24.0, 18.0));
                ui.painter().rect_filled(badge, 9.0, EMBER);
                ui.painter().text(badge.center(), Align2::CENTER_CENTER, changed.to_string(), strong(13.0), Color32::from_rgb(255, 227, 211));
            }
            if on {
                sunline(ui, l, Rect::from_x_y_ranges(cell.x_range(), line.bottom() - 1.0..=line.bottom() + 2.0));
            }
            if response.clicked() {
                self.view.tab = t;
                self.view.find.clear();
                self.view.look.clear();
                self.view.open = None;
            }
        }
    }

    /// The Quality tab: a section in each row, with one choice for all of it; opened, each option by itself.
    fn groups(&mut self, ui: &mut egui::Ui, l: &str, room: f32) {
        for (section, icon, by) in GROUPS {
            let keys = self.keys_of(section);
            let open = self.view.open == Some(section);
            let calm = self.view.open.is_none();
            let tall = if calm { (room / GROUPS.len() as f32).clamp(62.0, 92.0) } else { 60.0 };
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
            let look = format!("#{section}");
            self.point(ui, rect, &look, true);
            let line = rect.shrink2(vec2(16.0, 0.0));
            let wide = 282.0_f32.min(line.width() * 0.52);
            // The name opens it.
            let words = part(l, line, 0.0, line.width() - wide - 12.0);
            let response = ui.interact(words, Id::new(("section", section)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                self.view.open = (!open).then_some(section);
                self.view.kinds = false;
            }
            let side = if calm { 44.0 } else { 36.0 };
            let tile = Rect::from_center_size(part(l, words, 0.0, side).center(), vec2(side, side));
            ui.painter().rect_filled(tile, 10.0, RAISED);
            draw_icon(ui.painter(), tile.center(), icon, SUNSET_PEACH);
            let words = part(l, words, side + 12.0, words.width());
            let name = SECTIONS[section];
            put(ui, l, words.translate(vec2(0.0, -11.0)), tr(l, name.0, name.1), strong(if calm { 16.0 } else { 14.5 }), TEXT);
            let changed = keys.iter().filter(|k| self.changed(k)).count();
            let level = self.level(section);
            let n = keys.len();
            let mut en = format!("{n} options");
            let mut ar = if (3..=10).contains(&n) { format!("{n} خيارات") } else { format!("{n} خيارًا") };
            if changed > 0 {
                en += &format!(" · {changed} changed");
                ar += &format!(" · غيّرت {changed}");
            }
            if by.is_none() && level.is_none() {
                en = format!("Mixed · {en}");
                ar = format!("مخصّصة · {ar}");
            }
            let under = words.translate(vec2(0.0, 11.0));
            let end = put(ui, l, under, tr(l, &en, &ar), plain(13.0), if changed > 0 { SUNSET_PEACH } else { QUIET });
            chevron(ui, pos2(part(l, under, end + 11.0, end + 11.0).left(), under.center().y), 3.5, open);
            let place = part(l, line, line.width() - wide, line.width());
            match by {
                Some(key) => self.choose(ui, l, key, place),
                None => {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
                    if let Some(v) = control(&mut child, l, &look, &LEVELS, level.unwrap_or("?"), level != Some("default")) {
                        for key in self.leveled(section) {
                            self.write(key, v);
                        }
                    }
                }
            }
            if !open {
                continue;
            }
            // The textures' distances are many and alike: under a line of their own, after the rest.
            let kind = |k: &&str| k.starts_with("tex_lod_scale_") && *k != "tex_lod_scale_global";
            let (kinds, rest): (Vec<_>, Vec<_>) = keys.into_iter().filter(|k| Some(*k) != by).partition(kind);
            for key in rest {
                self.option(ui, l, key, 40.0, Some(Listed { indent: 48.0, named: false }));
            }
            if kinds.is_empty() {
                continue;
            }
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            let line = part(l, rect, 64.0, rect.width() - 16.0);
            let end = put(ui, l, line, tr(l, &format!("Texture distance by kind ({})", kinds.len()), &format!("مسافة الخامات حسب النوع ({})", kinds.len())), strong(14.5), if response.hovered() { TEXT } else { Color32::from_rgb(205, 195, 217) });
            chevron(ui, pos2(part(l, line, end + 14.0, end + 14.0).left(), line.center().y), 3.5, self.view.kinds);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.view.kinds = !self.view.kinds;
            }
            if self.view.kinds {
                for key in kinds {
                    self.option(ui, l, key, 40.0, Some(Listed { indent: 64.0, named: false }));
                }
            }
        }
    }

    /// One option: its name, and its choices on the far side. In a list its text is beside the list, and what the
    /// player changed has a button that puts it back. Gives the room left between the name and the choices.
    fn option(&mut self, ui: &mut egui::Ui, l: &str, key: &'static str, tall: f32, list: Option<Listed>) -> Rect {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        self.point(ui, rect, key, list.is_some());
        let changed = self.changed(key);
        let works = self.applies(key);
        let line = if let Some(list) = list { part(l, rect, 16.0 + list.indent, rect.width() - 16.0) } else { rect };
        let switch = key != LINE_SHOWS && self.choices(key).iter().all(|c| matches!(c.1, "On" | "Off"));
        let wide = if switch { 46.0 } else if list.is_some() { 282.0_f32.min((rect.width() - 32.0) * 0.52) } else { (line.width() * 0.585).clamp(200.0, 300.0) };
        let mut words = part(l, line, 0.0, (line.width() - wide - 10.0).max(60.0));
        if list.is_some() && changed {
            let back = Rect::from_center_size(part(l, words, words.width() - 13.0, words.width() - 13.0).center(), vec2(26.0, 26.0));
            words = part(l, words, 0.0, words.width() - 32.0);
            let response = ui.interact(back, Id::new(("back", key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr(l, "Back to the original", "إعادة إلى الأصلي"));
            draw_icon(ui.painter(), back.center(), Icon::Undo, if response.hovered() && ui.is_enabled() { TEXT } else { SUNSET_PEACH });
            if response.clicked() {
                self.write(key, self.base(key));
            }
        }
        let (en, ar) = self.name(key);
        let color = if list.is_none() || changed { TEXT } else { Color32::from_rgb(205, 195, 217) };
        let end = put(ui, l, words, tr(l, en, ar), plain(14.5), if works { color } else { color.gamma_multiply(0.38) });
        if list.is_some_and(|list| list.named) && words.width() - end > 40.0 {
            let (en, ar) = SECTIONS[self.section_of(key)];
            put(ui, l, part(l, words, end + 7.0, words.width()), tr(l, &format!("· {en}"), &format!("· {ar}")), plain(13.0), QUIET);
        }
        let place = part(l, line, line.width() - wide, line.width());
        ui.scope(|ui| {
            if !works {
                ui.disable();
            }
            self.choose(ui, l, key, place);
        });
        part(l, words, end + 14.0, words.width())
    }

    /// An option's choices, and the one pressed.
    fn choose(&mut self, ui: &mut egui::Ui, l: &str, key: &'static str, place: Rect) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
        if key == LINE_SHOWS {
            if let Some(k) = line_keys(&child, l, place, &self.s.line_shows) {
                self.s.line_shows = line_pressed(&self.s.line_shows, k);
            }
            return;
        }
        if let Some(v) = control(&mut child, l, key, &self.choices(key), &self.read(key), self.changed(key)) {
            self.write(key, v);
        }
    }

    /// A row under the mouse: lit in a list, and its text comes beside the list or in the bar below.
    fn point(&mut self, ui: &egui::Ui, rect: Rect, look: &str, list: bool) {
        let on = ui.rect_contains_pointer(rect);
        if on {
            self.view.pointed = look.to_owned();
        }
        if list {
            if on || self.view.look.is_empty() {
                self.view.look = look.to_owned();
            }
            if self.view.look == look {
                ui.painter().rect_filled(rect.shrink2(vec2(6.0, 1.0)), 8.0, POINTED);
            }
            if ui.min_rect().top() < rect.top() - 1.0 {
                ui.painter().hline(rect.shrink2(vec2(16.0, 0.0)).x_range(), rect.top(), Stroke::new(1.0_f32, Color32::from_rgb(42, 31, 58)));
            }
        }
    }

    /// Beside the list: a sky whose sun is as high as the choice, the option's text, and the way back to the original.
    fn beside(&mut self, ui: &mut egui::Ui, l: &str, rect: Rect) {
        let look = self.view.look.clone();
        let group = look.strip_prefix('#').and_then(|s| s.parse::<usize>().ok());
        let by = group.and_then(|g| GROUPS.iter().find(|x| x.0 == g)).and_then(|g| g.2);
        let Some(key) = group.map(|_| by.unwrap_or("")).or_else(|| self.known(&look)) else { return };
        ui.painter().rect_filled(rect, 14.0, SUNSET_PANEL);
        let band = Rect::from_min_size(rect.min, vec2(rect.width(), 124.0));
        let top = egui::Rounding { nw: 14.0, ne: 14.0, ..Default::default() };
        let mut facts: Vec<(String, String)> = Vec::new();
        let drawn = matches!(key, "resolution" | "upscaler" | "upscaler_mode").then(|| self.drawn_at()).flatten();
        if let Some((full, by)) = drawn {
            // The size the game is drawn at, inside the size it is shown at.
            ui.painter().rect_filled(band, top, Color32::from_rgb(43, 22, 64));
            let high = (186.0 * full.1 as f32 / full.0 as f32).min(96.0);
            let outer = Rect::from_center_size(band.center(), vec2(high * full.0 as f32 / full.1 as f32, high));
            ui.painter().rect_stroke(outer, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(168, 148, 196)));
            let inner = Rect::from_center_size(outer.center(), outer.size() * vec2(by.0 as f32 / full.0 as f32, by.1 as f32 / full.1 as f32));
            let light = shade(ui.ctx(), "drawn", [4, 64], |_, v| SUN.lerp_to_gamma(SUNSET_ACTION, v));
            egui::Image::new((light.id(), inner.size())).rounding(3.0).paint_at(ui, inner);
            ui.painter().text(inner.center(), Align2::CENTER_CENTER, format!("{}x{}", by.0, by.1), strong(13.0), SUNSET_BG);
            facts.push((tr(l, "Drawn at", "تُرسم بدقة"), format!("{}x{}", by.0, by.1)));
            facts.push((tr(l, "Shown at", "وتُعرض بدقة"), format!("{}x{}", full.0, full.1)));
        } else if key == LINE_SHOWS || (key == F9_LOOK && self.s.f9_line) {
            // The line where it is in the game: in the corner of the picture.
            sky_band(ui, band, 0.55, false);
            line_drawn(ui, band, &self.s.line_shows);
        } else {
            let height = self.height(group, key);
            sky_band(ui, band, height.unwrap_or(0.5), height.is_none());
        }
        let (name, text, note, back) = match group {
            Some(g) => {
                let n = self.leveled(g).len();
                let text = if by.is_some() {
                    ("The option that matters most here. Press the name for the rest.".to_owned(), "أهم خيار في هذا القسم. اضغط الاسم لبقية خياراته.".to_owned())
                } else {
                    (format!("One choice sets {} at once and leaves the rest. Press the name to set each by itself.", counted_en(n)), format!("اختيار واحد يضبط {} معًا، ويترك البقية كما هي. اضغط الاسم لضبط كل خيار وحده.", counted(n as u64, "خيارًا واحدًا", "خيارين", "خيارات", "خيارًا")))
                };
                (SECTIONS[g], text, true, self.keys_of(g).into_iter().filter(|k| self.changed(k)).collect::<Vec<_>>())
            }
            None => {
                facts.extend(self.facts(l, key));
                let note = self.item(key).is_some_and(|i| matches!(i.section, 3..=7)) && !WEIGHS.iter().any(|w| w.0 == key);
                (self.name(key), self.text(key, false), note, if self.changed(key) { vec![key] } else { vec![] })
            }
        };
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.left() + 16.0, band.bottom() + 12.0), rect.max - vec2(16.0, 16.0))).layout(egui::Layout::top_down(text_align(l))));
        let ui = &mut inside;
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.y = 6.0;
        paragraph(ui, l, (name.0, name.1), strong(16.0), TEXT, 4);
        paragraph(ui, l, (&text.0, &text.1), plain(14.5), Color32::from_rgb(217, 207, 228), 12);
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, v) in facts {
            fact(ui, l, 32.0, k, v, TEXT);
        }
        ui.add_space(8.0);
        if note {
            paragraph(ui, l, ("One of the game's own; its effect on PC was not measured.", "من خيارات اللعبة نفسها، ولم يُقَس أثره على الكمبيوتر."), plain(13.0), QUIET, 4);
        }
        if !back.is_empty() {
            let place = Rect::from_min_max(pos2(rect.left() + 16.0, rect.bottom() - 52.0), rect.max - vec2(16.0, 16.0));
            let name = if group.is_some() { tr(l, "Section back to the original", "إعادة القسم إلى الأصلي") } else { tr(l, "Back to the original", "إعادة إلى الأصلي") };
            if ui.put(place, egui::Button::new(bold(name, 14.5)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, Color32::from_rgb(112, 92, 134))).rounding(10.0)).clicked() {
                for key in back {
                    self.write(key, self.base(key));
                }
            }
        }
    }

    /// How high the sun stands for a choice, from 0 to 1; none while it is the original's.
    fn height(&self, group: Option<usize>, key: &str) -> Option<f32> {
        let level = |v: &str| Some(match v { "low" | "off" | "lightest" => 0.05, "medium" | "light" => 0.35, "high" => 0.7, "ultra" | "on" | "full" | "boost" => 1.0, _ => 0.6 });
        if let (Some(g), "") = (group, key) {
            return self.level(g).filter(|v| *v != "default").and_then(level);
        }
        let (values, now) = (self.choices(key), self.read(key));
        if let Some(steps) = steps(key, &values) {
            let base = steps.iter().position(|v| v.0 == "default");
            let at = steps.iter().position(|v| v.0 == now).filter(|_| self.changed(key)).or(base)?;
            return Some(at as f32 / (steps.len() - 1) as f32);
        }
        if key != LINE_SHOWS && values.iter().all(|c| matches!(c.1, "On" | "Off")) {
            return Some(if values.iter().any(|c| c.0 == now && c.1 == "On") { 1.0 } else { 0.0 });
        }
        if self.changed(key) { level(&now) } else { None }
    }

    /// When a choice works, what it weighs on, and what the original is.
    fn facts(&self, l: &str, key: &str) -> Vec<(String, String)> {
        let mut facts: Vec<(String, String)> = Vec::new();
        if key == LINE_SHOWS {
            facts.extend(LINE.map(|(_, label, name, _)| (label.to_owned(), tr(l, name.0, name.1))));
        }
        let text = self.item(key).map(|i| i.desc_en).or(own(key).map(|o| o.3 .0)).unwrap_or_default().to_lowercase();
        let when = if text.contains("next start") { Some(("at the next start", "في التشغيل التالي")) } else if text.contains("pause while") { Some(("after a short pause", "بعد توقف قصير")) } else if text.contains("at once") { Some(("at once", "فورًا")) } else { None };
        if let Some((en, ar)) = when {
            facts.push((tr(l, "Applies", "يُطبَّق"), tr(l, en, ar)));
        }
        if let Some((_, en, ar)) = WEIGHS.iter().find(|w| w.0 == key) {
            facts.push((tr(l, "Load on", "أثره على"), tr(l, en, ar)));
        }
        if let Some(item) = self.item(key) {
            let first = item.values[0];
            let shown = match original(key, item.values) {
                Some(n) => format!("{n}{}", if item.values.last().is_some_and(|v| v.1.ends_with('%')) { "%" } else { "" }),
                None if key == "resolution" => self.base(key).to_owned(),
                None if first.1 == "Original" => tr(l, "the game's choice", "تختاره اللعبة"),
                None => tr(l, first.1, first.2),
            };
            facts.push((tr(l, "Original", "الأصلي"), shown));
        }
        facts
    }

    /// The size on the screen and the size the engine draws at before it is raised (its own steps, to 16 pixels).
    fn drawn_at(&self) -> Option<((u32, u32), (u32, u32))> {
        let on = |k: &str| !matches!(f10::value(&self.s.engine_game, k), "default" | "off");
        let by = match f10::value(&self.s.engine_game, "upscaler_mode") {
            "native" => 1.0,
            "ultra quality" => 0.77,
            "quality" => 0.667,
            "balanced" => 0.58,
            "performance" => 0.5,
            "ultra performance" => 0.333,
            _ => return None,
        };
        let size = self.read("resolution");
        let (w, h) = if size == "default" { self.base("resolution") } else { &size }.split_once('x')?;
        let full: (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
        let less = |n: u32| if by == 1.0 { n } else { (n as f32 * by / 16.0).round() as u32 * 16 };
        (on("upscaler") || on("neural_rendering")).then_some((full, (less(full.0), less(full.1))))
    }

    /// The bar beside Play: the ways back, and (`say`: nothing else is said there) what the game starts with, or what
    /// the option under the mouse does.
    pub(crate) fn graphics_bar(&mut self, ui: &mut egui::Ui, say: bool) {
        let l = self.s.lang.clone();
        let words = beside_play(ui, &l, |far| {
            if quiet_button(far, tr(&l, "All back to the original", "إعادة الكل إلى الأصلي"), 36.0).clicked() {
                let before = Box::new(self.s.clone());
                self.s.original_graphics();
                self.view.undo = Some(before);
            }
            if self.view.undo.is_some() && quiet_button(far, tr(&l, "Undo", "تراجع"), 36.0).clicked() {
                if let Some(b) = self.view.undo.take() {
                    let s = &mut self.s;
                    (s.game, s.engine_game, s.rtx, s.vsync, s.f9_start) = (b.game, b.engine_game, b.rtx, b.vsync, b.f9_start);
                    (s.preset, s.preset_values, s.custom) = (b.preset, b.preset_values, b.custom);
                    (s.f9_line, s.line_shows) = (b.f9_line, b.line_shows);
                }
            }
        });
        if !say || words.width() < 120.0 {
            return;
        }
        // (Beside the list its text is there already.)
        let told = (!self.view.all || ui.ctx().screen_rect().width() < 1036.0).then(|| self.known(&self.view.pointed)).flatten();
        if let Some(key) = told {
            let (en, ar) = self.text(key, true);
            let line = tr(&l, &en, &ar);
            if width(ui, &line, plain(13.0)) <= words.width() && !line.is_empty() {
                put(ui, &l, words, line, plain(13.0), Color32::from_rgb(217, 207, 228));
                return;
            }
            if !line.is_empty() {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(words).layout(egui::Layout::top_down(text_align(&l))));
                child.add_space((words.height() - 40.0).max(0.0) / 2.0);
                paragraph(&mut child, &l, (&en, &ar), plain(13.0), Color32::from_rgb(217, 207, 228), 2);
                return;
            }
        }
        let named = |key: &str| self.choices(key).iter().find(|c| c.0 == self.read(key)).map(|c| tr(&l, c.1, c.2)).unwrap_or_default();
        let on = |key: &str| self.fits(key) && !matches!(self.read(key).as_str(), "default" | "off");
        let preset = self.s.preset.map_or(("My own", "إعداداتي"), |p| (p.text().0, p.text().1));
        let head = joined(&l, vec![tr(&l, preset.0, preset.1), if self.s.engine4 { ENGINE4 } else { ENGINE5 }.to_owned()]);
        let mut parts = Vec::new();
        if on("resolution") {
            parts.push(named("resolution"));
        }
        if on("upscaler") {
            let mode = if on("upscaler_mode") { named("upscaler_mode") } else { String::new() };
            parts.push(if l == "ar" { format!("{mode} {}", named("upscaler")) } else { format!("{} {mode}", named("upscaler")) }.trim().to_owned());
        }
        if on("frame_generation") {
            let by = self.read("frame_generation");
            parts.push(tr(&l, &format!("frame gen {by}"), &format!("توليد {by}")));
        }
        if self.s.rtx {
            parts.push(tr(&l, "ray tracing", "تتبع الأشعة"));
        }
        if on("neural_rendering") {
            parts.push("DLSS 5".to_owned());
        }
        if parts.is_empty() {
            parts.push(tr(&l, "Every setting is the game's own", "كل الإعدادات كما هي في اللعبة"));
        }
        put(ui, &l, words.translate(vec2(0.0, -10.0)), head, strong(14.5), TEXT);
        put(ui, &l, words.translate(vec2(0.0, 11.0)), joined(&l, parts), plain(13.0), Color32::from_rgb(191, 180, 205));
    }

    fn item(&self, key: &str) -> Option<&'static f10::Item> {
        self.s.items().iter().find(|i| i.key == key)
    }

    /// The key itself, of an option there is.
    fn known(&self, key: &str) -> Option<&'static str> {
        self.item(key).map(|i| i.key).or(own(key).map(|o| o.0))
    }

    fn name(&self, key: &str) -> (&'static str, &'static str) {
        self.item(key).map(|i| (i.en, i.ar)).or(own(key).map(|o| o.2)).unwrap_or_default()
    }

    fn section_of(&self, key: &str) -> usize {
        self.item(key).map(section).or(own(key).map(|o| o.1)).unwrap_or_default()
    }

    /// What an option does; `short`: in a line. Without when it applies, which is said by itself beside the list.
    fn text(&self, key: &str, short: bool) -> (String, String) {
        if key == "native" && self.s.native {
            let (en, ar) = native_note(self.s.engine4);
            return (en.to_owned(), ar.to_owned());
        }
        let Some(item) = self.item(key) else {
            let (en, ar) = own(key).map(|o| o.3).unwrap_or_default();
            return if short { (en.to_owned(), ar.to_owned()) } else { (untimed(en), untimed(ar)) };
        };
        let (mut en, mut ar) = if short {
            let (en, ar) = f10::brief(key, item.desc_en, item.desc_ar);
            (en.to_owned(), ar.to_owned())
        } else if item.desc_ar.contains("لم يُختبر أثرها") {
            Default::default()
        } else {
            (untimed(item.desc_en), untimed(item.desc_ar))
        };
        // What the card allows: NVIDIA stops RTX 40 at 2x by DLSS; more goes through MFG Unlocker (on by itself).
        if key == "frame_generation" && gpu_found().flatten().is_some_and(|(_, c)| c.contains("RTX 40")) {
            en += " 2x also turns on inside the game; choose 3x and 4x here before Play.";
            ar += " يمكن تشغيل 2x من داخل اللعبة، أما 3x و4x فاخترهما هنا قبل التشغيل.";
        }
        (en.trim().to_owned(), ar.trim().to_owned())
    }

    /// The options of a section that do something as things are chosen now.
    fn keys_of(&self, s: usize) -> Vec<&'static str> {
        let mut keys: Vec<&'static str> = self.s.items().iter().filter(|i| section(i) == s).map(|i| i.key).chain(OWN.iter().filter(|o| o.1 == s).map(|o| o.0)).filter(|k| self.applies(k)).collect();
        // Ray tracing beside the upscaling it goes with.
        if let (Some(from), Some(to)) = (keys.iter().position(|k| *k == "ray_tracing"), keys.iter().rposition(|k| matches!(*k, "upscaler" | "upscaler_mode"))) {
            let key = keys.remove(from);
            keys.insert(to + 1, key);
        }
        // What F9 is, before how it looks.
        if let Some(to) = keys.iter().position(|k| matches!(*k, "panel_position" | "panel_scale")) {
            let (f9, mut rest): (Vec<_>, Vec<_>) = keys.into_iter().partition(|k| matches!(*k, F9_LOOK | LINE_SHOWS | "f9_start"));
            rest.splice(to..to, f9);
            keys = rest;
        }
        keys
    }

    /// Whether an option is there at all: in this engine, and for this card.
    fn fits(&self, key: &str) -> bool {
        let amd = self.s.gpu == Gpu::Amd;
        match key {
            "amd_water" => amd,
            "native" => self.s.native_ready(),
            "overlay_arabic" => self.s.lang == "ar",
            MFG => !amd,
            k if own(k).is_some() => true,
            k if self.item(k).is_none() || DEAD_OPTIONS.contains(&k) => false,
            "anti_lag" => amd,
            "reflex" | "ray_reconstruction" | "beer_rr" | "frame_warp" => !amd,
            k => !amd || !(k.starts_with("neural_rendering") || k.starts_with("nr_")),
        }
    }

    /// Whether an option does anything beside the others as chosen: one that does not is left out of the lists.
    fn applies(&self, key: &str) -> bool {
        let chosen = &self.s.engine_game;
        let on = |k: &str| !matches!(f10::value(chosen, k), "default" | "off");
        let nr = self.s.gpu != Gpu::Amd && on("neural_rendering");
        self.fits(key) && match key {
            "ray_reconstruction" => self.s.engine_has(&["dlss/nvngx_dlssd.dll"]),
            // Each needs a file of NVIDIA's that Sunline does not bring: there once the player has put it in.
            "beer_rr" => on(key) || self.s.engine_has(&["dlss/nvngx_dlssd.dll"]),
            "frame_warp" => on(key) || self.s.engine_has(&["dlss/nvngx_latewarp.dll"]),
            // DLSS 5 turns DLSS upscaling on with it.
            "upscaler_mode" | "upscaler_sharpening" | "upscaler_sharpener" => on("upscaler") || nr,
            "scaling_mode" => !on("upscaler") && !nr,
            "frame_generator" => on("frame_generation"),
            "gamma" => !on("hdr"),
            LINE_SHOWS => self.s.f9_line,
            // The line stays in its corner.
            "panel_position" => !self.s.f9_line,
            "motion_blur_limit" | "motion_blur_scale" => f10::value(chosen, "motion_blur") != "off",
            // RenoDX's HDR has rows of its own, in F10.
            k if k.starts_with("hdr_") => f10::value(chosen, "hdr") == "on",
            k if k.starts_with("neural_rendering_") || k.starts_with("nr_") => nr,
            // The ray-traced shadows go with ray tracing's own switch.
            k if k.starts_with("rt_") => self.s.rtx,
            _ => true,
        }
    }

    /// The choices that work on this card and with what is beside the engine; what is chosen now stays seen.
    fn choices(&self, key: &str) -> Vec<Choice> {
        match key {
            "engine" => return vec![("5", "5.0 NEW", "5.0 NEW"), ("4", "4.0", "4.0")],
            F9_LOOK => return vec![("line", "Sunline line", "سطر Sunline"), ("original", "Original", "الأصلية")],
            CONSOLE => return vec![("series-s", "Series S", "Series S"), ("series-x", "Series X", "Series X")],
            MFG => return vec![("", "By itself", "تلقائي"), ("1", "On", "تشغيل"), ("0", "Off", "إيقاف")],
            _ => {}
        }
        let Some(item) = self.item(key) else { return vec![("off", "Off", "إيقاف"), ("on", "On", "تشغيل")] };
        let now = f10::value(&self.s.engine_game, key);
        let amd = self.s.gpu == Gpu::Amd;
        let fsr = amd || f10::value(&self.s.engine_game, "frame_generator") == "fsr";
        item.values.iter().copied().filter(|(v, ..)| *v == now || match (key, *v) {
            ("upscaler" | "frame_generator", "dlss") => !amd,
            // FSR makes one frame for each of the game's.
            ("frame_generation", "3x" | "4x") => !fsr,
            ("upscaler", "xess") => self.s.engine_has(&["xess/libxess.dll"]),
            ("frame_generator", "xess") => self.s.engine_has(&["xess/libxess_fg.dll", "xess/libxell.dll"]),
            _ => true,
        }).collect()
    }

    fn read(&self, key: &str) -> String {
        let s = &self.s;
        let on = match key {
            "ray_tracing" => s.rtx,
            "vsync" => s.vsync,
            "native" => s.native,
            "amd_water" => s.amd_water_fix,
            "f9_start" => s.f9_start,
            "overlay_arabic" => s.overlay_arabic,
            F9_LOOK => return if s.f9_line { "line" } else { "original" }.to_owned(),
            LINE_SHOWS => return s.line_shows.clone(),
            "engine" => return if s.engine4 { "4" } else { "5" }.to_owned(),
            CONSOLE => return s.console().to_owned(),
            MFG => return s.mfg().to_owned(),
            _ => return f10::value(&s.engine_game, key).to_owned(),
        };
        if on { "on" } else { "off" }.to_owned()
    }

    fn write(&mut self, key: &str, v: &str) {
        let on = v == "on";
        match key {
            "ray_tracing" => {
                self.s.rtx = on;
                self.s.apply_rtx();
                // The switch is part of the preset, not a change of the player's own.
                if self.s.preset.is_some() {
                    self.s.preset_values = Some(self.s.current_values());
                }
            }
            "vsync" => self.s.vsync = on,
            "native" => self.s.native = on,
            "amd_water" => self.s.amd_water_fix = on,
            "f9_start" => self.s.f9_start = on,
            F9_LOOK => self.s.f9_line = v == "line",
            "overlay_arabic" => self.s.overlay_arabic = on,
            "engine" => {
                self.adopt_f10();
                self.s.engine4 = v == "4";
                self.shader_sizes = None;
                self.shader_delete = None;
            }
            MFG if v.is_empty() => {
                self.s.game.remove(MFG);
            }
            CONSOLE | MFG => {
                self.s.game.insert(key.into(), v.into());
            }
            _ => {
                self.s.engine_game.insert(key.into(), v.into());
                if (key, v) == ("frame_generator", "fsr") && matches!(f10::value(&self.s.engine_game, "frame_generation"), "3x" | "4x") {
                    self.s.engine_game.insert("frame_generation".into(), "2x".into());
                }
            }
        }
    }

    /// The value an option goes back to: the game's own, and for the picture's size the screen's.
    fn base(&self, key: &str) -> &'static str {
        match key {
            "resolution" => hardware::peek().map_or("default", |hw| hardware::resolution(hw.screen)),
            MFG => "",
            _ => "default",
        }
    }

    fn changed(&self, key: &str) -> bool {
        let now = self.read(key);
        match self.item(key) {
            Some(i) => now != self.base(key) && differs(key, i.values, &now),
            None => key == MFG && !now.is_empty(),
        }
    }

    /// The options of a section that have the four levels.
    fn leveled(&self, s: usize) -> Vec<&'static str> {
        let levels = |k: &&str| self.item(k).is_some_and(|i| ["low", "ultra"].iter().all(|v| i.values.iter().any(|c| c.0 == *v)));
        self.keys_of(s).into_iter().filter(levels).collect()
    }

    /// The level all of a section has, if it is one.
    fn level(&self, s: usize) -> Option<&'static str> {
        let mut all = self.leveled(s).into_iter().map(|k| self.read(k));
        let first = all.next()?;
        all.all(|v| v == first).then(|| LEVELS.iter().find(|c| c.0 == first).map(|c| c.0)).flatten()
    }
}

/// How an option is drawn in a list: how far in, and with its section's name.
#[derive(Clone, Copy)]
struct Listed {
    indent: f32,
    named: bool,
}

fn own(key: &str) -> Option<&'static Own> {
    OWN.iter().find(|o| o.0 == key)
}

/// A text without the sentence that says when the option applies.
fn untimed(t: &str) -> String {
    t.split_inclusive(". ").filter(|s| !(s.contains("Applies ") || s.contains("ُطبَّق"))).collect::<String>().trim().to_owned()
}

fn counted_en(n: usize) -> String {
    if n == 1 { "one option".to_owned() } else { format!("{n} options") }
}

pub(crate) fn plain(size: f32) -> FontId {
    FontId::proportional(size)
}

pub(crate) fn strong(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

pub(crate) fn width(ui: &egui::Ui, text: &str, font: FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, TEXT)).size().x
}

/// The part of `rect` from `a` to `b`, counted from the side the language is read from.
pub(crate) fn part(l: &str, rect: Rect, a: f32, b: f32) -> Rect {
    let x = if l == "ar" { rect.right() - b..=rect.right() - a } else { rect.left() + a..=rect.left() + b };
    Rect::from_x_y_ranges(x, rect.y_range())
}

/// A line of text in the middle of `rect`'s height, from the reading side; smaller when it does not fit. Its width.
pub(crate) fn put(ui: &egui::Ui, l: &str, rect: Rect, text: String, font: FontId, color: Color32) -> f32 {
    let wide = width(ui, &text, font.clone()).min(rect.width());
    let (at, side) = if l == "ar" { (rect.right_center(), Align2::RIGHT_CENTER) } else { (rect.left_center(), Align2::LEFT_CENTER) };
    fitted(ui.painter(), at, side, text, font, color, rect.width());
    wide
}

/// Text over the width there is, in at most `most` lines; Arabic broken into lines here, as [`tr_wrap`] does.
pub(crate) fn paragraph(ui: &mut egui::Ui, l: &str, (en, ar): (&str, &str), font: FontId, color: Color32, most: usize) {
    let room = ui.available_width();
    let mut text = tr_wrap(l, en, ar, (room / (font.size * 0.44)) as usize);
    if l == "ar" && text.lines().count() > most {
        text = text.lines().take(most).collect::<Vec<_>>().join("\n");
    }
    if text.is_empty() {
        return;
    }
    let high = (font.size * 1.55).round();
    let mut job = egui::text::LayoutJob::default();
    job.append(&text, 0.0, egui::TextFormat { font_id: font, color, line_height: Some(high), ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: if l == "ar" { f32::INFINITY } else { room }, max_rows: most, ..Default::default() };
    job.halign = text_align(l);
    let galley = ui.fonts(|f| f.layout_job(job));
    let (space, _) = ui.allocate_exact_size(vec2(room, galley.size().y), Sense::hover());
    ui.painter().galley(if l == "ar" { space.right_top() } else { space.left_top() }, galley, color);
}

/// Three colours from 0 to 1.
pub(crate) fn mix(c: [(u8, u8, u8); 3], t: f32) -> Color32 {
    let c = c.map(|(r, g, b)| Color32::from_rgb(r, g, b));
    if t < 0.6 { c[0].lerp_to_gamma(c[1], t / 0.6) } else { c[1].lerp_to_gamma(c[2], (t - 0.6) / 0.4) }
}

/// A picture made here once, its colour asked for each point (0 to 1 across and down).
pub(crate) fn shade(ctx: &egui::Context, name: &'static str, size: [usize; 2], color: impl Fn(f32, f32) -> Color32) -> egui::TextureHandle {
    let id = Id::new(("shade", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let [w, h] = size;
    let pixels = (0..w * h).map(|i| color(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32)).collect();
    let t = ctx.load_texture(name, egui::ColorImage { size, pixels }, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// The sun over the horizon (`sky`'s lower edge): lit, in the dusk, or a ring that waits for the player's own choice.
pub(crate) fn sun(ui: &egui::Ui, sky: Rect, at: egui::Pos2, r: f32, lit: bool, ring: bool) {
    let p = ui.painter().with_clip_rect(sky.intersect(ui.clip_rect()));
    if ring {
        p.circle_stroke(at, r - 1.0, Stroke::new(2.0_f32, if lit { SUN } else { DUSK }));
        return;
    }
    let disc = shade(ui.ctx(), if lit { "sun" } else { "moon" }, [96, 96], |u, v| {
        let c = mix(if lit { [(255, 227, 176), (255, 176, 126), (255, 142, 137)] } else { [(211, 169, 182), (170, 128, 158), (146, 100, 143)] }, v);
        c.gamma_multiply((48.0 - 96.0 * ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt()).clamp(0.0, 1.0))
    });
    p.image(disc.id(), Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// The horizon's own line: from the sun's light on the reading side to the dusk.
pub(crate) fn sunline(ui: &egui::Ui, l: &str, rect: Rect) {
    let mut mesh = egui::Mesh::default();
    for (i, (at, color)) in [(0.0, SUN), (0.55, SUNSET_ACTION), (1.0, Color32::from_rgb(196, 88, 138))].into_iter().enumerate() {
        let x = part(l, rect, at * rect.width(), at * rect.width()).left();
        mesh.colored_vertex(pos2(x, rect.top()), color);
        mesh.colored_vertex(pos2(x, rect.bottom()), color);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// The views of a page, side by side at the far end of its title's `line`: the open one raised. Their width, and the
/// one pressed.
pub(crate) fn views(ui: &egui::Ui, l: &str, line: Rect, pad: f32, names: &[String], now: usize) -> (f32, Option<usize>) {
    let wide: Vec<f32> = names.iter().map(|n| width(ui, n, strong(14.5)) + pad).collect();
    let all = wide.iter().sum::<f32>() + 6.0;
    let bar = part(l, line, line.width() - all, line.width()).shrink2(vec2(0.0, 3.0));
    ui.painter().rect(bar, 10.0, WELL, Stroke::new(1.0_f32, EDGE));
    let (mut x, mut pressed) = (3.0, None);
    for (i, name) in names.iter().enumerate() {
        let cell = part(l, bar, x, x + wide[i]).shrink2(vec2(0.0, 3.0));
        x += wide[i];
        if now == i {
            ui.painter().rect_filled(cell, 7.0, RAISED);
        }
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, name, strong(14.5), if now == i { TEXT } else { QUIET });
        if ui.interact(cell, Id::new(("view", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && now != i {
            pressed = Some(i);
        }
    }
    (all, pressed)
}

/// Keys of the game with what each opens, spread over `line`.
pub(crate) fn key_caps(ui: &egui::Ui, l: &str, line: Rect, keys: &[(&str, &str, &str)]) {
    let caps: Vec<f32> = keys.iter().map(|k| (width(ui, k.0, strong(13.0)) + 12.0).max(31.0)).collect();
    let names: Vec<String> = keys.iter().map(|k| tr(l, k.1, k.2)).collect();
    let wide: Vec<f32> = names.iter().zip(&caps).map(|(n, cap)| cap + 6.0 + width(ui, n, plain(13.0))).collect();
    let gap = ((line.width() - wide.iter().sum::<f32>()) / (keys.len() - 1).max(1) as f32).clamp(6.0, 40.0);
    let mut x = 0.0;
    for (i, name) in names.into_iter().enumerate() {
        let cap = Rect::from_center_size(part(l, line, x, x + caps[i]).center(), vec2(caps[i], 22.0));
        ui.painter().rect(cap, 7.0, Color32::TRANSPARENT, Stroke::new(1.0_f32, Color32::from_rgb(78, 60, 102)));
        ui.painter().text(cap.center(), Align2::CENTER_CENTER, keys[i].0, strong(13.0), Color32::from_rgb(217, 207, 228));
        put(ui, l, part(l, line, x + caps[i] + 6.0, x + wide[i] + 1.0), name, plain(13.0), QUIET);
        x += wide[i] + gap;
    }
}

/// A card's top: a sky 124 high whose sun stands from the sea (0) to clear of it (1), or a ring.
pub(crate) fn sky_band(ui: &mut egui::Ui, band: Rect, height: f32, ring: bool) {
    let sky = shade(ui.ctx(), "sky wide", [4, 248], |_, v| if v < 0.677 { mix([(43, 22, 64), (109, 42, 102), (201, 82, 124)], v / 0.677) } else { mix([(138, 58, 108), (84, 40, 75), (33, 23, 46)], (v - 0.677) / 0.323) });
    egui::Image::new((sky.id(), band.size())).rounding(egui::Rounding { nw: 14.0, ne: 14.0, ..Default::default() }).paint_at(ui, band);
    let (x, horizon) = (band.center().x, band.top() + 84.0);
    sun(ui, Rect::from_min_max(band.min, pos2(band.right(), horizon)), pos2(x, horizon - 60.0 * (0.13 + 1.1 * height) + 30.0), 30.0, true, ring);
    for (down, wide) in [(6.0, 56.0), (13.0, 40.0), (21.0, 22.0)] {
        ui.painter().rect_filled(Rect::from_center_size(pos2(x, horizon + down), vec2(wide, 2.0)), 1.0, SUN.gamma_multiply(0.25 + if ring { 0.0 } else { 0.6 * height }));
    }
}

/// A line of facts: what it is, and on the far side the fact.
pub(crate) fn fact(ui: &mut egui::Ui, l: &str, tall: f32, name: String, value: String, color: Color32) {
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0_f32, EDGE));
    let end = put(ui, l, line, name, plain(13.0), QUIET);
    far(ui, l, line, value, plain(13.0), color, line.width() - end - 8.0);
}

/// [`put`] at the far end of `rect`, in `room` at most.
pub(crate) fn far(ui: &egui::Ui, l: &str, rect: Rect, text: String, font: FontId, color: Color32, room: f32) {
    let (at, side) = if l == "ar" { (rect.left_center(), Align2::LEFT_CENTER) } else { (rect.right_center(), Align2::RIGHT_CENTER) };
    fitted(ui.painter(), at, side, text, font, color, room);
}

/// The bar beside Play: `buttons` at its far end, and the room left for words.
pub(crate) fn beside_play(ui: &mut egui::Ui, l: &str, buttons: impl FnOnce(&mut egui::Ui)) -> Rect {
    let mut room = ui.available_rect_before_wrap();
    room.max.x -= 8.0;
    let dir = if l == "ar" { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(dir));
    buttons(&mut child);
    part(l, room, 0.0, (room.width() - child.min_rect().width() - 16.0).max(0.0))
}

fn chevron(ui: &egui::Ui, at: egui::Pos2, r: f32, up: bool) {
    let y = if up { -r / 2.0 } else { r / 2.0 };
    ui.painter().add(egui::Shape::line(vec![at + vec2(-r, -y), at + vec2(0.0, y), at + vec2(r, -y)], Stroke::new(1.4_f32, Color32::from_rgb(168, 148, 196))));
}

/// An on/off switch over its response: the sun lit on the plum when on, dusk in the dark when off.
pub(crate) fn switch(ui: &egui::Ui, response: &egui::Response, on: bool) {
    let (place, t) = (response.rect, ui.ctx().animate_bool_responsive(response.id, on));
    ui.painter().rect(place, 12.0, WELL.lerp_to_gamma(EMBER, t), Stroke::new(1.0_f32, Color32::from_rgb(78, 60, 102).lerp_to_gamma(EMBER, t)));
    ui.painter().circle_filled(pos2(egui::lerp(place.left() + 12.0..=place.right() - 12.0, t), place.center().y), 8.0, Color32::from_rgb(138, 118, 166).lerp_to_gamma(SUN, t));
}

/// An option's choices in the ui's own rectangle: a switch for on and off, a slider for many numbers, buttons side by
/// side when they fit, else a list. `lit`: what is chosen is a change. Returns the value picked.
pub(crate) fn control(ui: &mut egui::Ui, l: &str, id: &str, values: &[Choice], now: &str, lit: bool) -> Option<&'static str> {
    let rect = Rect::from_center_size(ui.max_rect().center(), vec2(ui.max_rect().width(), 30.0));
    let at = values.iter().position(|v| v.0 == now);
    if values.iter().all(|v| matches!(v.1, "On" | "Off")) {
        let on = at.is_some_and(|i| values[i].1 == "On");
        let place = part(l, rect, rect.width() - 44.0, rect.width()).shrink2(vec2(0.0, 3.0));
        let response = ui.interact(place, Id::new((id, "switch")), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        switch(ui, &response, on);
        return response.clicked().then(|| values.iter().find(|v| (v.1 == "On") != on).map(|v| v.0)).flatten();
    }
    if let Some(steps) = steps(id, values) {
        return slider(ui, l, id, rect, &steps, now, lit);
    }
    // A few numbers go from low to high too.
    let mut values = values.to_vec();
    if values.iter().all(|v| numeric(v.1)) {
        values.sort_by(|a, b| number(a.1).unwrap_or_default().total_cmp(&number(b.1).unwrap_or_default()));
    }
    let at = values.iter().position(|v| v.0 == now);
    let names: Vec<String> = values.iter().map(|v| tr(l, v.1, v.2)).collect();
    let need: Vec<f32> = names.iter().map(|n| width(ui, n, strong(14.5)) + 9.0).collect();
    let inner = rect.width() - 6.0;
    let sum = need.iter().sum::<f32>();
    if names.len() > 6 || sum > inner {
        return list(ui, l, id, rect, &names, at, lit).map(|i| values[i].0);
    }
    ui.painter().rect(rect, 10.0, WELL, Stroke::new(1.0_f32, EDGE));
    // As wide as each other, unless one needs more.
    let same = inner / names.len() as f32;
    let even = need.iter().all(|n| *n <= same);
    let mut picked = None;
    let mut x = 3.0;
    for (i, name) in names.iter().enumerate() {
        let wide = if even { same } else { need[i] + (inner - sum) / names.len() as f32 };
        let cell = part(l, rect, x, x + wide).shrink2(vec2(0.0, 3.0));
        x += wide;
        let response = ui.interact(cell, Id::new((id, i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = at == Some(i);
        if on && lit {
            ui.painter().rect_filled(cell, 7.0, EMBER);
        } else if on {
            ui.painter().rect_stroke(cell, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(98, 78, 124)));
        } else if response.hovered() && ui.is_enabled() {
            ui.painter().rect_filled(cell, 7.0, Color32::from_rgb(44, 31, 62));
        }
        let color = if on && lit { Color32::from_rgb(255, 244, 238) } else if on { Color32::from_rgb(225, 215, 236) } else { QUIET };
        let font = if on && lit { strong(14.5) } else { plain(14.5) };
        if let Some(name) = values[i].1.strip_suffix(" NEW") {
            let new = width(ui, "NEW", strong(12.5));
            let all = width(ui, name, font.clone()) + 6.0 + new;
            ui.painter().text(pos2(cell.center().x - all / 2.0, cell.center().y), Align2::LEFT_CENTER, name, font, color);
            ui.painter().text(pos2(cell.center().x + all / 2.0, cell.center().y), Align2::RIGHT_CENTER, "NEW", strong(12.5), READY_GREEN);
        } else {
            ui.painter().text(cell.center(), Align2::CENTER_CENTER, name, font, color);
        }
        if response.clicked() && !on {
            picked = Some(values[i].0);
        }
    }
    picked
}

/// The figures of Sunline's line, each on or off by itself, in the line's own order. Returns the one pressed.
fn line_keys(ui: &egui::Ui, l: &str, place: Rect, shows: &str) -> Option<&'static str> {
    let rect = Rect::from_center_size(place.center(), vec2(place.width(), 30.0));
    let gap = 6.0;
    let wide = (rect.width() - gap * (LINE.len() - 1) as f32) / LINE.len() as f32;
    let mut pressed = None;
    for (i, (key, label, name, _)) in LINE.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2(i as f32 * (wide + gap), 1.0), vec2(wide, 28.0));
        let on = shows.split(',').any(|s| s == *key);
        let response = ui.interact(cell, Id::new((LINE_SHOWS, i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr(l, name.0, name.1));
        let fill = if on { EMBER } else if response.hovered() && ui.is_enabled() { Color32::from_rgb(44, 31, 62) } else { WELL };
        ui.painter().rect(cell, 8.0, fill, Stroke::new(1.0_f32, if on { EMBER } else { EDGE }));
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, label, if on { strong(13.0) } else { plain(13.0) }, if on { Color32::from_rgb(255, 244, 238) } else { QUIET });
        if response.clicked() {
            pressed = Some(*key);
        }
    }
    pressed
}

/// Sunline's line as the game has it, in the upper left corner of `band`: a little smaller when all of it does not fit.
fn line_drawn(ui: &egui::Ui, band: Rect, shows: &str) {
    let shown: Vec<_> = LINE.iter().filter(|i| shows.split(',').any(|s| s == i.0)).collect();
    let cells = |s: f32| -> Vec<[(String, FontId, Color32, f32); 3]> {
        shown
            .iter()
            .map(|(_, label, _, value)| {
                let number = value.trim_end_matches(['G', '%']);
                let text = |t: &str, size: f32, color: Color32| (t.to_owned(), strong(size * s), color, width(ui, t, strong(size * s)));
                [text(label, 9.5, Color32::from_rgb(255, 190, 160)), text(number, 12.5, Color32::from_rgb(255, 250, 246)), text(&value[number.len()..], 9.0, Color32::from_rgb(214, 190, 214))]
            })
            .collect()
    };
    let long = |cells: &[[(String, FontId, Color32, f32); 3]], s: f32| 17.0 * s + cells.iter().map(|c| c.iter().map(|t| t.3).sum::<f32>() + 4.0 * s).sum::<f32>() + 11.0 * s * cells.len().saturating_sub(1) as f32;
    let whole = long(&cells(1.0), 1.0);
    let s = (band.width() / whole).min(1.0);
    let cells = cells(s);
    let rect = Rect::from_min_size(band.min, vec2(long(&cells, s).min(band.width()), 21.0 * s));
    let round = egui::Rounding { nw: 14.0, se: 8.0 * s, ne: if rect.width() > band.width() - 14.0 { 14.0 } else { 0.0 }, sw: 0.0 };
    ui.painter().rect_filled(rect, round, Color32::from_rgba_unmultiplied(40, 19, 54, 214));
    sunline(ui, "en", Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.5), pos2(rect.right() - 4.0 * s, rect.bottom())));
    let mut x = rect.left() + 7.0 * s;
    for cell in cells {
        for (i, (text, font, color, wide)) in cell.into_iter().enumerate() {
            ui.painter().text(pos2(x, rect.center().y - 0.5), Align2::LEFT_CENTER, text, font, color);
            x += wide + if i == 0 { 3.0 * s } else if i == 1 { s } else { 0.0 };
        }
        x += 11.0 * s;
    }
}

/// Many numbers: a line with a mark where the original is, and the value at its far end.
fn slider(ui: &mut egui::Ui, l: &str, id: &str, rect: Rect, steps: &[Choice], now: &str, lit: bool) -> Option<&'static str> {
    let base = steps.iter().position(|v| v.0 == "default");
    let at = steps.iter().position(|v| v.0 == now).filter(|_| lit).or(base);
    let track = part(l, rect, 8.0, rect.width() - 62.0);
    let last = (steps.len() - 1) as f32;
    let x = |i: f32| { let d = i / last * track.width(); part(l, track, d, d).left() };
    let response = ui.interact(part(l, rect, 0.0, rect.width() - 54.0), Id::new((id, "slider")), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let bar = |to: f32| Rect::from_two_pos(pos2(x(0.0), track.center().y - 2.0), pos2(x(to), track.center().y + 2.0));
    ui.painter().rect_filled(bar(last), 2.0, Color32::from_rgb(58, 44, 80));
    let knob = at.map_or(last / 2.0, |i| i as f32);
    if at.is_some() && lit {
        sunline(ui, l, bar(knob));
    } else if at.is_some() {
        ui.painter().rect_filled(bar(knob), 2.0, Color32::from_rgb(106, 87, 132));
    }
    if let Some(i) = base {
        ui.painter().rect_filled(Rect::from_center_size(pos2(x(i as f32), track.center().y), vec2(2.0, 12.0)), 1.0, Color32::from_rgb(168, 148, 196));
    }
    let center = pos2(x(knob), track.center().y);
    let fill = if at.is_none() { SUNSET_PANEL } else if lit { SUN } else { PALE };
    ui.painter().circle(center, 7.0, fill, Stroke::new(2.0_f32, if at.is_none() { Color32::from_rgb(106, 87, 132) } else { SUNSET_PANEL }));
    let value = match at {
        Some(i) if Some(i) == base => original(id, &[steps[i]]).map(|n| format!("{n}{}", if steps[0].1.ends_with('%') || steps[steps.len() - 1].1.ends_with('%') { "%" } else { "" })).unwrap_or_default(),
        Some(i) => tr(l, steps[i].1, steps[i].2),
        None => tr(l, "Original", "الأصلي"),
    };
    far(ui, l, rect, value, plain(14.5), if lit { Color32::from_rgb(255, 244, 238) } else { Color32::from_rgb(191, 180, 205) }, 48.0);
    let pointer = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked())?;
    let along = if l == "ar" { track.right() - pointer.x } else { pointer.x - track.left() };
    let to = steps[(along / track.width() * last).round().clamp(0.0, last) as usize].0;
    (to != now && !(to == "default" && !lit)).then_some(to)
}

/// Many names: the chosen one, and the rest in a list that opens under it. Returns the place of the one picked.
pub(crate) fn list(ui: &mut egui::Ui, l: &str, id: &str, rect: Rect, names: &[String], at: Option<usize>, lit: bool) -> Option<usize> {
    let response = ui.interact(rect, Id::new((id, "list")), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let edge = if lit { EMBER } else if response.hovered() && ui.is_enabled() { Color32::from_rgb(78, 60, 102) } else { EDGE };
    ui.painter().rect(rect, 10.0, WELL, Stroke::new(1.0_f32, edge));
    let shown = at.map_or_else(|| tr(l, "Original", "الأصلي"), |i| names[i].clone());
    put(ui, l, part(l, rect, 12.0, rect.width() - 30.0), shown, if lit { strong(14.5) } else { plain(14.5) }, if lit { Color32::from_rgb(255, 217, 194) } else { Color32::from_rgb(205, 195, 217) });
    let popup = Id::new((id, "popup"));
    let opened = response.clicked();
    if opened {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    chevron(ui, pos2(part(l, rect, rect.width() - 17.0, rect.width() - 17.0).left(), rect.center().y), 4.0, ui.memory(|m| m.is_popup_open(popup)));
    let side = if rect.bottom() + 250.0 > ui.ctx().screen_rect().bottom() { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
    egui::popup::popup_above_or_below_widget(ui, popup, &response, side, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            let mut picked = None;
            for (i, name) in names.iter().enumerate() {
                let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                if opened && at == Some(i) {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                if at == Some(i) || response.hovered() {
                    ui.painter().rect_filled(line, 7.0, if at == Some(i) { EMBER } else { Color32::from_rgb(62, 46, 86) });
                }
                put(ui, l, line.shrink2(vec2(10.0, 0.0)), name.clone(), plain(14.5), TEXT);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && at != Some(i) {
                    picked = Some(i);
                }
            }
            picked
        }).inner
    }).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sliders go from low to high with the original's number in its place, once; that number is no change.
    #[test]
    fn the_line_keeps_its_order_and_one_figure_at_least() {
        assert_eq!(line_all(), "fps,fg,vram,ram,cpu,gpu");
        assert_eq!(line_pressed(&line_all(), "ram"), "fps,fg,vram,cpu,gpu");
        assert_eq!(line_pressed("vram,cpu,gpu", "fps"), "fps,vram,cpu,gpu");
        assert_eq!(line_pressed("gpu", "gpu"), "gpu");
    }

    #[test]
    fn numbers_go_from_low_to_high() {
        for items in [engine_settings::ENGINE_ITEMS, &engine5_settings::ENGINE5_ITEMS] {
            for item in items {
                assert!(!differs(item.key, item.values, "default"), "{}", item.key);
                assert!(section(item) < SECTIONS.len());
                let Some(steps) = steps(item.key, item.values) else { continue };
                let base = original(item.key, item.values);
                let numbers: Vec<f32> = steps.iter().map(|v| if v.0 == "default" { base.unwrap() } else { number(v.1).unwrap() }).collect();
                assert!(numbers.windows(2).all(|n| n[0] < n[1]), "{} {numbers:?}", item.key);
                assert_eq!(steps.iter().any(|v| v.0 == "default"), base.is_some(), "{}", item.key);
            }
            let item = items.iter().find(|i| i.key == "draw_scale").unwrap();
            assert!(differs(item.key, item.values, "80%") && !differs(item.key, item.values, "100%"));
        }
        assert_eq!((number("Original (70%)"), number("-1.5"), number("Off")), (Some(70.0), Some(-1.5), None));
    }

    /// Every option is on a tab, once.
    #[test]
    fn each_section_has_its_tab() {
        let mut all: Vec<usize> = TABS.iter().flat_map(|t| t.2).copied().collect();
        all.sort();
        assert_eq!(all, (0..SECTIONS.len()).collect::<Vec<_>>());
        assert!(GROUPS.iter().all(|g| TABS[QUALITY].2.contains(&g.0)) && GROUPS.len() == TABS[QUALITY].2.len());
    }

    /// When an option applies is said by itself, not twice.
    #[test]
    fn a_text_without_its_time() {
        assert_eq!(untimed("Fewer people. Applies at the next start."), "Fewer people.");
        assert_eq!(untimed("ناس أقل. يُطبَّق فورًا. يخفف الحمل."), "ناس أقل. يخفف الحمل.");
    }
}
