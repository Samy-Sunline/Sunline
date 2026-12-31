//! The Cheats page: the ready sets as one sky from night to blaze, every cheat under it with nothing to open, and beside
//! Play what each one does and which will start. The cheats are rows of the menu in the game (F4, see [`mods::Cheat`]).

use super::*;
use egui::{pos2, vec2, Align2, Id, Rect, Sense};
use graphics_page::{beside_play, list, mix, part, plain, put, shade, strong, sun, sunline, switch, width};
use graphics_page::{EDGE, SUN};
use mods::{Cheat, CheatSet, Cheats};

const HEAD: Color32 = Color32::from_rgb(255, 201, 172);
const SOFT: Color32 = Color32::from_rgb(191, 180, 205);

/// Each set: its name, the line under it, that line in a small window, how large its sun is, and how much of it is up.
type Set = (CheatSet, (&'static str, &'static str), (&'static str, &'static str), (&'static str, &'static str), f32, f32);
const SETS: [Set; 3] = [
    (CheatSet::Off, ("No cheats", "بدون غش"), ("The menu waits on F4", "القائمة تنتظرك في F4"), ("The menu waits on F4", "القائمة تنتظرك في F4"), 40.0, 0.16),
    (CheatSet::Story, ("Easy story", "راحة في القصة"), ("Stamina, fuel, ammo, no hunger", "ركض وبنزين وذخيرة، ولا جوع"), ("Stamina, fuel, ammo", "ركض وبنزين وذخيرة"), 46.0, 0.62),
    (CheatSet::Chaos, ("Chaos", "فوضى"), ("Every power, police after you", "كل القوى، والشرطة خلفك"), ("Every power", "كل القوى"), 48.0, 1.08),
];

/// A group: its icon, its name and its cheats.
type Group = (Icon, &'static str, &'static str, &'static [Cheat]);
const PLAYER: Group = (Icon::Person, "Player", "اللاعب", &mods::CHEATS_PLAYER);
const VEHICLE: Group = (Icon::Car, "Vehicle", "المركبة", &mods::CHEATS_VEHICLE);
const PEOPLE: Group = (Icon::Shield, "Police and people", "الشرطة والناس", &mods::CHEATS_POLICE);
const WEAPONS: Group = (Icon::Target, "Weapons", "السلاح", &mods::CHEATS_WEAPONS);
const MONEY: Group = (Icon::Coin, "Money", "المال", &mods::CHEATS_MONEY);
/// Beside each other; in a small window two columns, the page scrolls.
const WIDE: [&[Group]; 3] = [&[PLAYER], &[VEHICLE, PEOPLE], &[WEAPONS, MONEY]];
const SMALL: [&[Group]; 2] = [&[PLAYER, MONEY], &[VEHICLE, PEOPLE, WEAPONS]];

/// What the page keeps while Sunline is open.
#[derive(Default)]
pub(crate) struct View {
    /// The cheat under the mouse now, for the bar.
    pointed: Option<&'static Cheat>,
    /// Before the last change: whether the menu was on, and the cheats.
    was: Option<(bool, Cheats)>,
}

impl App {
    fn cheats_dir(&self) -> PathBuf {
        self.s.engine_dir().join("target").join("release").join("mods")
    }

    fn cheats_menu(&self) -> bool {
        self.s.mods_on.get(mods::CHEATS).copied().unwrap_or(false)
    }

    /// Before any change: kept for Undo, and the menu goes on with the cheat.
    fn cheats_change(&mut self, now: &Cheats) {
        self.cheats.was = Some((self.cheats_menu(), now.clone()));
        self.s.mods_on.insert(mods::CHEATS.to_owned(), true);
    }

    pub(crate) fn cheats_card(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let pointed = self.cheats.pointed.take();
        let bottom = ui.max_rect().bottom();
        // On a very wide window the page stays together, in the middle.
        let side = ((ui.available_width() - 1240.0) / 2.0).max(0.0);
        egui::Frame::none().inner_margin(egui::Margin::symmetric(side, 0.0)).show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| ui.add_enabled_ui(!running, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if !mods::home().join(mods::CHEATS).join("Kerosene.asi").is_file() {
                    page_title(ui, tr(&l, "Cheats", "الغش"), None);
                    ui.label(RichText::new(words(ui, &l, "The cheat files are not in Sunline's mods folder: download Sunline again and extract all of it.", "ملفات الغش غير موجودة في مجلد مودات Sunline: نزّل Sunline من جديد وفك الملف كاملًا.")).color(graphics_page::WARNING));
                    return;
                }
                let now = Cheats::read(&self.cheats_dir());
                let small = ui.available_width() < 760.0;
                self.cheats_header(ui, &l, small);
                ui.add_space(12.0);
                let room = bottom - ui.cursor().top();
                self.cheats_sky(ui, &l, &now, if small { 104.0 } else { (room - 12.0 - 11.0 * 40.0 - 16.0).clamp(112.0, 170.0) });
                ui.add_space(10.0);

                let columns: &[&[Group]] = if small { &SMALL } else { &WIDE };
                let lines = |c: &[Group]| c.iter().map(|g| g.3.len() + 1).sum::<usize>() as f32;
                let most = columns.iter().map(|c| lines(c)).fold(0.0, f32::max);
                let tall = if small { 40.0 } else { ((bottom - ui.cursor().top() - 16.0) / most).clamp(38.0, 46.0) };
                let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), most * tall + 14.0), Sense::hover());
                let each = (area.width() - 10.0 * (columns.len() - 1) as f32) / columns.len() as f32;
                ui.scope(|ui| {
                    if !self.cheats_menu() {
                        ui.set_opacity(0.55);
                    }
                    for (i, groups) in columns.iter().enumerate() {
                        let card = part(&l, area, i as f32 * (each + 10.0), i as f32 * (each + 10.0) + each);
                        ui.painter().rect_filled(card, 14.0, SUNSET_PANEL);
                        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(14.0, 6.0))).layout(egui::Layout::top_down(egui::Align::Min)));
                        inside.spacing_mut().item_spacing.y = 0.0;
                        for (g, group) in groups.iter().enumerate() {
                            self.cheats_group(&mut inside, &l, &now, group, tall, g > 0);
                        }
                    }
                });
                if small {
                    ui.add_space(10.0);
                }
            }));
        });
        if self.cheats.pointed.map(|c| c.key) != pointed.map(|c| c.key) {
            ui.ctx().request_repaint();
        }
    }

    /// The title, and on the far side the menu's own switch with its key in the game.
    fn cheats_header(&mut self, ui: &mut egui::Ui, l: &str, small: bool) {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        put(ui, l, line, tr(l, "Cheats", "الغش"), strong(26.0), TEXT);
        let on = self.cheats_menu();
        let place = Rect::from_center_size(part(l, line, line.width() - 44.0, line.width()).center(), vec2(44.0, 24.0));
        let response = ui.interact(place, Id::new("cheats menu"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        switch(ui, &response, on);
        if response.clicked() {
            self.s.mods_on.insert(mods::CHEATS.to_owned(), !on);
        }
        let cap = Rect::from_center_size(part(l, line, line.width() - 86.0, line.width() - 54.0).center(), vec2(32.0, 24.0));
        ui.painter().rect(cap, 7.0, Color32::TRANSPARENT, Stroke::new(1.0_f32, Color32::from_rgb(78, 60, 102)));
        let quiet = Color32::from_rgb(217, 207, 228);
        ui.painter().text(cap.center(), Align2::CENTER_CENTER, "F4", strong(13.0), quiet);
        let name = if small { tr(l, "Cheat menu", "قائمة الغش") } else { tr(l, "Cheat menu in the game", "قائمة الغش داخل اللعبة") };
        let wide = width(ui, &name, plain(14.5));
        put(ui, l, part(l, line, line.width() - 96.0 - wide, line.width() - 95.0), name, plain(14.5), quiet);
    }

    /// The ready sets: a third of one sky each, the light on the chosen one.
    fn cheats_sky(&mut self, ui: &mut egui::Ui, l: &str, now: &Cheats, tall: f32) {
        let small = tall < 110.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        let horizon = rect.bottom() - if small { 52.0 } else { 58.0 };
        // From the reading side: night, dusk, blaze.
        let from = |u: f32| if l == "ar" { 1.0 - u } else { u };
        let dark = |c: Color32, a: f32| c.lerp_to_gamma(SUNSET_BG, a);
        let (air, sea) = (Rect::from_min_max(rect.min, pos2(rect.right(), horizon)), Rect::from_min_max(pos2(rect.left(), horizon), rect.max));
        let over = shade(ui.ctx(), if l == "ar" { "cheats air ar" } else { "cheats air" }, [128, 48], |u, v| dark(mix([(43, 27, 68), (138, 58, 112), (240, 112, 95)], from(u)), 0.62 * (1.0 - v / 0.9).max(0.0)));
        let under = shade(ui.ctx(), if l == "ar" { "cheats sea ar" } else { "cheats sea" }, [128, 32], |u, v| dark(mix([(42, 28, 64), (109, 47, 99), (168, 72, 90)], from(u)), 0.30 + 0.32 * v));
        egui::Image::new((over.id(), air.size())).rounding(egui::Rounding { nw: 14.0, ne: 14.0, ..Default::default() }).paint_at(ui, air);
        egui::Image::new((under.id(), sea.size())).rounding(egui::Rounding { sw: 14.0, se: 14.0, ..Default::default() }).paint_at(ui, sea);

        let on = self.cheats_menu();
        let third = rect.width() / 3.0;
        let cells: Vec<Rect> = (0..3).map(|i| part(l, rect, i as f32 * third, (i + 1) as f32 * third)).collect();
        let mut veils = [0.0; 3];
        let mut lit = [false; 3];
        for (i, (set, ..)) in SETS.iter().enumerate() {
            let cell = cells[i];
            let response = ui.interact(cell, Id::new(("cheat set", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            lit[i] = on && now.is(*set) || response.hovered() && ui.is_enabled();
            veils[i] = 0.5 * (1.0 - ui.ctx().animate_bool_with_time(Id::new(("cheat light", i)), lit[i], 0.18));
            if response.clicked() {
                self.cheats_change(now);
                mods::choose_cheat_set(&self.cheats_dir(), *set);
            }
        }
        // The dusk over the two others, softly into the light.
        let mut veil = egui::Mesh::default();
        for (n, (at, i)) in [(0.0, 0), (0.28, 0), (0.38, 1), (0.62, 1), (0.72, 2), (1.0, 2)].into_iter().enumerate() {
            let x = part(l, rect, at * rect.width(), at * rect.width()).left();
            let color = Color32::from_rgba_unmultiplied(SUNSET_BG.r(), SUNSET_BG.g(), SUNSET_BG.b(), (veils[i] * 255.0) as u8);
            veil.colored_vertex(pos2(x, rect.top()), color);
            veil.colored_vertex(pos2(x, rect.bottom()), color);
            if n > 0 {
                let k = 2 * n as u32;
                veil.add_triangle(k - 2, k - 1, k);
                veil.add_triangle(k - 1, k, k + 1);
            }
        }
        ui.painter().add(egui::Shape::mesh(veil));
        for (i, (set, name, line, short, size, up)) in SETS.iter().enumerate() {
            let (cell, line) = (cells[i], if small { short } else { line });
            let r = size / 2.0 * if small { 0.76 } else { 1.0 };
            let at = pos2(cell.center().x, horizon - 2.0 * r * up + r);
            if *set == CheatSet::Chaos {
                let p = ui.painter().with_clip_rect(air.intersect(ui.clip_rect()));
                for (far, a) in [(1.42, 0.5), (1.86, 0.26)] {
                    p.circle_stroke(at, r * far, Stroke::new(1.5_f32, if lit[i] { SUN } else { graphics_page::PALE }.gamma_multiply(a)));
                }
            }
            sun(ui, air, at, r, lit[i] && *set != CheatSet::Off, false);
            let (a, b) = if lit[i] { (Color32::WHITE, Color32::from_rgb(243, 230, 238)) } else { (Color32::from_rgb(227, 217, 236), Color32::from_rgb(195, 182, 210)) };
            fitted(ui.painter(), pos2(cell.center().x, horizon + if small { 16.0 } else { 20.0 }), Align2::CENTER_CENTER, tr(l, name.0, name.1), strong(16.0), a, cell.width() - 12.0);
            fitted(ui.painter(), pos2(cell.center().x, horizon + if small { 35.0 } else { 41.0 }), Align2::CENTER_CENTER, tr(l, line.0, line.1), plain(13.0), b, cell.width() - 12.0);
            if on && now.is(*set) {
                sunline(ui, l, Rect::from_center_size(pos2(cell.center().x, rect.bottom() - 1.5), vec2(96.0, 3.0)));
            }
        }
    }

    fn cheats_group(&mut self, ui: &mut egui::Ui, l: &str, now: &Cheats, group: &Group, tall: f32, rule: bool) {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        if rule {
            ui.painter().hline(line.expand2(vec2(14.0, 0.0)).x_range(), line.top(), Stroke::new(1.0_f32, EDGE));
        }
        draw_icon(ui.painter(), part(l, line, 9.0, 9.0).center(), group.0, HEAD);
        put(ui, l, part(l, line, 27.0, line.width()), tr(l, group.1, group.2), strong(14.5), HEAD);
        for c in group.3 {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
            if ui.rect_contains_pointer(line) {
                self.cheats.pointed = Some(c);
            }
            let hint = covered(now, c);
            let (at, on) = (now.at(c), now.on(c));
            let picked = ui.scope(|ui| {
                if hint.is_some() {
                    ui.disable();
                }
                let end = put(ui, l, part(l, line, 0.0, line.width() - if c.values[1].1 == "On" { 52.0 } else { 104.0 }), tr(l, c.en, c.ar), plain(14.5), TEXT);
                if let Some((en, ar)) = hint {
                    put(ui, l, part(l, line, end + 8.0, line.width() - 50.0), tr(l, en, ar), plain(13.0), SOFT);
                }
                if c.values[1].1 == "On" {
                    let place = Rect::from_center_size(part(l, line, line.width() - 44.0, line.width()).center(), vec2(44.0, 24.0));
                    let response = ui.interact(place, Id::new((c.key, "switch")), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    switch(ui, &response, on);
                    return response.clicked().then_some(!on as usize);
                }
                let mut names: Vec<String> = c.values.iter().map(|v| tr(l, v.1, v.2)).collect();
                let at = at.unwrap_or_else(|own| {
                    names.push(tr(l, &own, &own_ar(&own)));
                    names.len() - 1
                });
                let place = Rect::from_center_size(part(l, line, line.width() - 96.0, line.width()).center(), vec2(96.0, 30.0));
                list(ui, l, c.key, place, &names, Some(at), on).filter(|i| *i < c.values.len())
            }).inner;
            if let Some(v) = picked {
                self.cheats_change(now);
                mods::set_cheats(&self.cheats_dir(), [(c, v)]);
            }
        }
    }

    /// Beside Play: Undo, and (`say`: nothing else is said there) what the cheat under the mouse does, or which will start.
    pub(crate) fn cheats_bar(&mut self, ui: &mut egui::Ui, running: bool, say: bool) {
        let l = self.s.lang.clone();
        let words = beside_play(ui, &l, |ui| {
            if !running && self.cheats.was.is_some() && quiet_button(ui, tr(&l, "Undo", "تراجع"), 36.0).clicked() {
                if let Some((menu, was)) = self.cheats.was.take() {
                    self.s.mods_on.insert(mods::CHEATS.to_owned(), menu);
                    mods::cheats_back(&self.cheats_dir(), &was);
                }
            }
        });
        if !say || words.width() < 120.0 {
            return;
        }
        let two = |en: (&str, &str), ar: (&str, &str)| (tr(&l, en.0, ar.0), tr(&l, en.1, ar.1));
        let now = Cheats::read(&self.cheats_dir());
        let on: Vec<&Cheat> = mods::all_cheats().filter(|c| now.on(c)).collect();
        let (color, (head, line)) = if running {
            (READY_GREEN, two(("The game is running", "Change the cheats in its own menu now: F4, or L1+R1+L3+R3 on a pad."), ("اللعبة تعمل", "غيّر الغش الآن من القائمة داخلها: F4، أو L1+R1+L3+R3 في اليد.")))
        } else if let Some(c) = self.cheats.pointed {
            (TEXT, two((c.en, c.about.0), (c.ar, c.about.1)))
        } else if !self.cheats_menu() {
            (TEXT, two(("No cheat goes into the game", "Press any cheat or ready set and the menu comes on by itself."), ("لن يدخل أي غش إلى اللعبة", "اضغط أي غش أو وضع جاهز، فتعمل القائمة وحدها.")))
        } else if on.is_empty() {
            (TEXT, two(("No cheats at the start", "The menu is ready in the game: F4, or L1+R1+L3+R3 on a pad."), ("لا غش عند التشغيل", "القائمة جاهزة داخل اللعبة: F4، أو L1+R1+L3+R3 في اليد.")))
        } else {
            let n = on.len();
            let names: Vec<String> = on.iter().map(|c| {
                let value = now.at(c).map_or_else(|own| (own.clone(), own_ar(&own)), |i| (c.values[i].1.to_owned(), c.values[i].2.to_owned()));
                if c.values[1].1 == "On" { tr(&l, c.en, c.ar) } else { tr(&l, &format!("{} {}", c.en, value.0), &format!("{} {}", c.ar, value.1)) }
            }).collect();
            let head = tr(&l, &format!("{n} on, starting 5 seconds after you are in control"), &format!("الغش المفعّل: {n}، ويبدأ بعد 5 ثوانٍ من تحكمك بالشخصية"));
            (SUN, (head, as_many(names, |t| joined(&l, t), |t| width(ui, t, plain(13.0)) <= words.width())))
        };
        put(ui, &l, words.translate(vec2(0.0, -10.0)), head, strong(14.5), color);
        put(ui, &l, words.translate(vec2(0.0, 11.0)), line, plain(13.0), SOFT);
    }
}

/// A value chosen in the game's own menu, for Arabic.
fn own_ar(own: &str) -> String {
    own.replace(" m", " م").replace('×', "\u{200E}×")
}

/// Another cheat that is on does this one's work already.
fn covered(now: &Cheats, c: &Cheat) -> Option<(&'static str, &'static str)> {
    let on = |key: &str| mods::all_cheats().any(|c| c.key == key && now.on(c));
    match c.key {
        mods::HEAL if on(mods::GOD) => Some(("not needed", "يكفي God Mode")),
        mods::POLICE if on(mods::EVERYONE) => Some(("included", "مشمولة")),
        _ => None,
    }
}

/// As many of the names as fit on the line, and how many more there are.
fn as_many(names: Vec<String>, line: impl Fn(Vec<String>) -> String, fits: impl Fn(&str) -> bool) -> String {
    (1..=names.len()).rev().map(|n| {
        let mut some = names[..n].to_vec();
        if n < names.len() {
            some.push(format!("+{}", names.len() - n));
        }
        line(some)
    }).find(|t| fits(t)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_of_names_says_how_many_more() {
        let names: Vec<String> = ["one", "two", "three", "four"].map(String::from).to_vec();
        let of = |most: usize| as_many(names.clone(), |t| t.join(" "), |t| t.len() <= most);
        assert_eq!((of(99), of(10), of(1)), ("one two three four".to_owned(), "one two +2".to_owned(), String::new()));
    }

    /// Both arrangements hold every cheat.
    #[test]
    fn every_cheat_is_on_the_page_once() {
        for columns in [&WIDE[..], &SMALL[..]] {
            let mut keys: Vec<&str> = columns.iter().flat_map(|c| c.iter()).flat_map(|g| g.3.iter()).map(|c| c.key).collect();
            keys.sort();
            let mut all: Vec<&str> = mods::all_cheats().map(|c| c.key).collect();
            all.sort();
            assert_eq!(keys, all);
        }
    }
}
