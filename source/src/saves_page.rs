//! The Saves page: whose saves the game plays, and the earlier ones to go back to. Also what is done about them around
//! a game: brought up to date before it, given back after it, and the question that comes when both sides were played.

use super::*;
use saves::{game_running, stamp, Found, Past, Slot, Step, Store};
use std::time::{Duration, Instant, SystemTime};

pub(crate) struct Saves {
    main: Slot,
    /// What Sunline has of each, and what is in Vodka's and Tequila's own folders.
    here: [Option<Found>; 3],
    there: [Option<Found>; 3],
    past: Vec<Past>,
    seen: Instant,
    looking: bool,
    /// The drives were looked through too (once, when the page is first opened).
    searched: bool,
    busy: Option<Slot>,
    /// What the last press did, shown for a while.
    said: Result<String, String>,
    said_at: Instant,
    ask: Option<Ask>,
    /// The question is answered: the game that was asked for starts.
    play: bool,
    /// From before a game to after it: the saves are the engine's then.
    playing: bool,
}

/// Both sides were played apart from each other.
#[derive(Clone)]
struct Ask {
    slot: Slot,
    ours: Found,
    theirs: Found,
    play: bool,
}

pub(crate) type Shared = Arc<Mutex<Saves>>;

impl Saves {
    fn refresh(&mut self) {
        for slot in [Slot::Vodka, Slot::Tequila] {
            self.there[slot as usize] = self.theirs(slot).and_then(|p| saves::look(&p));
        }
        if let Some((main, here, past)) = Store::new().glance() {
            (self.main, self.here, self.past, self.seen) = (main, here, past, Instant::now());
        }
    }

    /// Where the other program's saves are, or were.
    fn theirs(&self, slot: Slot) -> Option<PathBuf> {
        self.there[slot as usize].as_ref().map(|f| f.saves.clone()).or_else(|| Store::new().link(slot).map(|(p, _)| p))
    }

    /// The other program was here, and its saves are gone from the PC.
    fn gone(&self, slot: Slot) -> bool {
        slot != Slot::Sunline && self.here[slot as usize].is_some() && self.there[slot as usize].is_none()
    }

    fn newest(&self, slot: Slot) -> Option<&Found> {
        [&self.here, &self.there].into_iter().filter_map(|a| a[slot as usize].as_ref()).max_by_key(|f| f.newest)
    }
}

pub(crate) fn open(ctx: &egui::Context) -> Shared {
    let mut first = Saves { main: Slot::Sunline, here: [None, None, None], there: [None, None, None], past: Vec::new(), seen: Instant::now(), looking: true, searched: false, busy: None, said: Ok(String::new()), said_at: Instant::now(), ask: None, play: false, playing: false };
    first.refresh();
    let shared = Arc::new(Mutex::new(first));
    look_for(&shared, false, ctx);
    shared
}

/// Finds Vodka's and Tequila's saves and brings Sunline's copy of each up to date, so it has them also if the
/// program is removed one day.
fn look_for(shared: &Shared, drives: bool, ctx: &egui::Context) {
    let (shared, ctx) = (shared.clone(), ctx.clone());
    std::thread::spawn(move || {
        let store = Store::new();
        let found = saves::search(&store, drives);
        let there = {
            let mut s = shared.lock().unwrap();
            for (now, new) in s.there.iter_mut().zip(found) {
                if new.as_ref().is_some_and(|n| now.as_ref().is_none_or(|now| n.newest > now.newest)) {
                    *now = new;
                }
            }
            s.looking = false;
            s.there.clone()
        };
        ctx.request_repaint();
        for slot in [Slot::Vodka, Slot::Tequila] {
            while shared.lock().unwrap().playing || game_running() {
                std::thread::sleep(Duration::from_secs(5));
            }
            // What cannot be done now (a file in use, a choice to make) is done when it is played.
            if let Some(f) = &there[slot as usize] {
                let _ = store.sync(slot, &f.saves);
            }
        }
        shared.lock().unwrap().refresh();
        ctx.request_repaint();
    });
}

/// Before the game: Sunline's copy of the other program's saves gets what was played there. False: the player has to
/// choose first, the question is on the screen.
pub(crate) fn before_play(shared: &Shared, l: &str) -> Result<bool, String> {
    shared.lock().unwrap().playing = true;
    let store = Store::new();
    let slot = store.main_now();
    let theirs = shared.lock().unwrap().theirs(slot);
    let Some(theirs) = theirs else { return Ok(true) };
    if game_running() {
        shared.lock().unwrap().playing = false;
        return Err(close_the_game(l));
    }
    let step = store.sync(slot, &theirs);
    let mut s = shared.lock().unwrap();
    s.playing = !matches!(step, Ok(Step::Choose(..)));
    s.refresh();
    match step {
        Ok(Step::Choose(ours, theirs)) => {
            s.ask = Some(Ask { slot, ours, theirs, play: true });
            Ok(false)
        }
        Ok(_) => Ok(true),
        // Sunline's copy is whole: the game goes on with it, and both sides are looked at again after.
        Err(e) => {
            let (en, ar) = error_words(&e);
            s.said = Err(tr(l, &format!("{}'s saves could not be read: {en}", slot.name()), &format!("تعذّرت قراءة حفظ {}: {ar}", slot.name())));
            Ok(true)
        }
    }
}

/// After the game: the other program gets what was played here.
pub(crate) fn after_play(shared: &Shared) {
    let store = Store::new();
    let slot = store.main_now();
    let theirs = shared.lock().unwrap().theirs(slot);
    if let Some(theirs) = theirs {
        for _ in 0..20 {
            if !game_running() {
                let _ = store.sync(slot, &theirs); // Tried again at the next start if it could not be.
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    let mut s = shared.lock().unwrap();
    s.playing = false;
    s.refresh();
}

pub(crate) fn close_the_game(l: &str) -> String {
    tr(l, "Close the game first: it writes to the saves while it runs.", "أغلق اللعبة أولًا، فهي تكتب في ملفات الحفظ أثناء عملها.")
}

enum Press {
    PlayWith(Slot, Option<PathBuf>),
    Keep,
    Back(Past),
    Answer(Ask, bool),
}

fn work(shared: &Shared, press: Press, l: String, ctx: egui::Context) {
    {
        let mut s = shared.lock().unwrap();
        s.busy = Some(match &press { Press::PlayWith(slot, _) => *slot, Press::Back(p) => p.slot, Press::Answer(a, _) => a.slot, Press::Keep => s.main });
        s.said = Ok(String::new());
    }
    let shared = shared.clone();
    std::thread::spawn(move || {
        let store = Store::new();
        let mut ask = None;
        let mut play = false;
        let playing = |slot: Slot| tr(&l, &format!("The game now plays {}'s saves.", slot.name()), &format!("تلعب الآن بحفظ {}.", slot.name()));
        let done = match press {
            Press::Answer(a, _) if game_running() => {
                ask = Some(a);
                Err(close_the_game(&l))
            }
            _ if game_running() => Err(close_the_game(&l)),
            Press::PlayWith(slot, theirs) => match theirs.or_else(|| store.link(slot).map(|(p, _)| p)).map(|p| store.sync(slot, &p)) {
                Some(Ok(Step::Choose(ours, theirs))) => {
                    ask = Some(Ask { slot, ours, theirs, play: false });
                    Ok(String::new())
                }
                // Without the other side Sunline's own copy still plays, when it has one.
                Some(Err(e)) => store.make_main(slot).map(|()| playing(slot)).map_err(|_| e),
                _ => store.make_main(slot).map(|()| playing(slot)),
            },
            Press::Keep => store.keep("manual").map(|yes| if yes { tr(&l, "Your progress is kept.", "حُفظ تقدّمك.") } else { tr(&l, "Nothing saved yet.", "لا يوجد حفظ بعد.") }),
            Press::Back(p) => store.go_back(&p).and_then(|()| store.link(p.slot).map_or(Ok(()), |(theirs, _)| store.give(p.slot, &theirs))).map(|()| {
                let (en, ar) = (when("en", &p.when), when_ar(&p.when));
                tr(&l, &format!("{}'s saves are back to {en}.", p.slot.name()), &format!("رجع حفظ {} إلى {ar}.", p.slot.name()))
            }),
            Press::Answer(a, ours) => {
                let done = store.choose(a.slot, &a.theirs.saves, ours).and_then(|()| store.make_main(a.slot)).map(|()| playing(a.slot));
                match &done {
                    Ok(_) => play = a.play,
                    Err(_) => ask = Some(a),
                }
                done
            }
        };
        let mut s = shared.lock().unwrap();
        s.refresh();
        (s.busy, s.ask, s.play, s.said_at) = (None, ask, play, Instant::now());
        s.said = done.map_err(|e| {
            let (en, ar) = error_words(&e);
            if e == close_the_game(&l) { e } else { tr(&l, &format!("It could not be done: {en}"), &format!("تعذّر ذلك: {ar}")) }
        });
        ctx.request_repaint();
    });
}

impl App {
    pub(crate) fn saves_page(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let shared = self.saves.clone();
        let mut s = shared.lock().unwrap();
        if !s.searched {
            (s.searched, s.looking) = (true, true);
            look_for(&shared, true, ui.ctx());
        }
        // The game may have saved since, here or there.
        if s.busy.is_none() && s.seen.elapsed() > Duration::from_secs(5) {
            s.refresh();
            if s.said_at.elapsed() > Duration::from_secs(12) {
                s.said = Ok(String::new());
            }
        }
        let mut press = None;
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| ui.add_enabled_ui(!running && s.busy.is_none(), |ui| {
            page_title(ui, tr(&l, "Saves", "التخزين"), None);
            let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let third = (ui.available_width() - 24.0) / 3.0;
                for slot in Slot::ALL {
                    press = save_tile(ui, &l, third, slot, &s).or(press.take());
                }
            });
            ui.add_space(8.0);
            strip(ui, &l, &s);
            press = past_card(ui, &l, &s).or(press.take());
        }));
        drop(s);
        if let Some(press) = press {
            work(&shared, press, l, ui.ctx().clone());
        }
    }

    /// Whose saves Play will use, on the home page; nothing for who has only Sunline's.
    pub(crate) fn saves_line(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let main = {
            let s = self.saves.lock().unwrap();
            if s.here[1..].iter().chain(&s.there[1..]).all(Option::is_none) {
                return;
            }
            s.main
        };
        row(ui, &l, |ui| {
            let (spot, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            draw_icon(ui.painter(), spot.center(), icon_of(main), SUNSET_PEACH);
            ui.label(RichText::new(tr(&l, &format!("Saves: {}", main.name()), &format!("الحفظ: {}", main.name()))).size(15.0).color(TEXT));
            if ui.add(egui::Button::new(RichText::new(tr(&l, "Change", "غيّره")).size(15.0).color(SUNSET_PEACH).underline()).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.page = Page::Saves;
            }
        });
    }

    /// The question when both sides were played: over everything, and the game does not start before the answer.
    pub(crate) fn saves_question(&mut self, ctx: &egui::Context) {
        let shared = self.saves.clone();
        let (ask, busy, wrong) = {
            let mut s = shared.lock().unwrap();
            if std::mem::take(&mut s.play) {
                drop(s);
                return self.start(ctx.clone());
            }
            let Some(ask) = s.ask.clone() else { return };
            (ask, s.busy.is_some(), s.said.clone().err())
        };
        let l = self.s.lang.clone();
        let mut answer = None;
        let mut screen = ctx.screen_rect();
        screen.min.y += 34.0; // The window's own bar stays in reach.
        egui::Area::new(egui::Id::new("saves question")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            ui.allocate_rect(screen, egui::Sense::click_and_drag());
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(190));
            let panel = egui::Rect::from_center_size(screen.center(), egui::vec2(660.0, 424.0));
            ui.painter().rect(panel, 18.0, SUNSET_PANEL, Stroke::new(1.0_f32, Color32::from_rgb(92, 72, 120)));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink2(egui::vec2(24.0, 18.0))).layout(egui::Layout::top_down(text_align(&l))));
            let ui = &mut inside;
            let name = ask.slot.name();
            ui.label(bold(tr(&l, "Where do you go on from?", "من أين تكمل؟"), 22.0));
            ui.label(RichText::new(tr_wrap(&l, &format!("You played in Sunline and in {name} apart from each other. Choose one: the other stays in \"Go back to an earlier time\"."), &format!("لعبت في Sunline وفي {name} كلٌّ على حدة. اختر واحدًا، والآخر يبقى في «ارجع إلى وقت سابق»."), 70)).size(14.5).color(QUIET));
            ui.add_space(8.0);
            let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let half = (ui.available_width() - 14.0) / 2.0;
                for (ours, whose, f) in [(true, Slot::Sunline, &ask.ours), (false, ask.slot, &ask.theirs)] {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(half, 286.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 16.0, Color32::from_rgb(45, 32, 62));
                    cover(ui, rect, 150.0, 16.0, whose, false);
                    let p = ui.painter().with_clip_rect(rect.shrink(6.0));
                    let (x, side) = side_of(&l, rect);
                    p.text(egui::pos2(x, rect.top() + 172.0), side, tr(&l, &format!("Played in {}", whose.name()), &format!("ما لعبته في {}", whose.name())), heavy(17.0), TEXT);
                    let at = stamp(f.newest);
                    p.text(egui::pos2(x, rect.top() + 198.0), side, tr(&l, &format!("{}, {}", when("en", &at), files_en(f.slots)), &format!("{}، {}", when_ar(&at), files_ar(f.slots))), egui::FontId::proportional(14.0), QUIET);
                    let foot = foot_of(rect);
                    let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    if busy {
                        ui.put(foot, egui::Spinner::new().size(22.0));
                    } else if ui.put(foot, egui::Button::new(bold(tr(&l, "Go on from here", "أكمل من هنا"), 15.0).color(SUNSET_BG)).fill(SUNSET_ACTION).rounding(20.0)).clicked() {
                        answer = Some(ours);
                    }
                }
            });
            if let Some(wrong) = wrong {
                ui.label(RichText::new(wrong).size(14.0).color(SUNSET_PEACH));
            }
        });
        if let Some(ours) = answer {
            work(&shared, Press::Answer(ask, ours), l, ctx.clone());
        }
    }
}

fn heavy(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("bold".into()))
}

fn icon_of(slot: Slot) -> Icon {
    [Icon::Sunset, Icon::Bottle, Icon::Cactus][slot as usize]
}

/// Where a line of a tile starts, and the side it is set on.
fn side_of(l: &str, rect: egui::Rect) -> (f32, egui::Align2) {
    if l == "ar" { (rect.right() - 16.0, egui::Align2::RIGHT_CENTER) } else { (rect.left() + 16.0, egui::Align2::LEFT_CENTER) }
}

/// A tile's button, along its foot.
fn foot_of(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(rect.left() + 14.0, rect.bottom() - 54.0), egui::pos2(rect.right() - 14.0, rect.bottom() - 14.0))
}

/// The picture at the head of a tile, cut to fill it.
fn cover(ui: &egui::Ui, tile: egui::Rect, height: f32, round: f32, slot: Slot, dim: bool) {
    let t = match slot {
        Slot::Sunline => picture(ui.ctx(), "sunset", include_bytes!("../assets/hero.jpg")),
        Slot::Vodka => picture(ui.ctx(), "vodka", include_bytes!("../assets/cover-vodka.png")),
        Slot::Tequila => picture(ui.ctx(), "tequila", include_bytes!("../assets/cover-tequila.png")),
    };
    let rect = egui::Rect::from_min_size(tile.min, egui::vec2(tile.width(), height));
    let size = t.size_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let seen = rect.size() / (size * scale);
    let uv = egui::Rect::from_center_size(egui::pos2(0.5, if slot == Slot::Sunline { 1.0 - seen.y / 2.0 } else { 0.5 }), seen);
    let tint = if dim { Color32::from_gray(90) } else { Color32::WHITE };
    egui::Image::new((t.id(), rect.size())).uv(uv).tint(tint).rounding(egui::Rounding { nw: round, ne: round, sw: 0.0, se: 0.0 }).paint_at(ui, rect);
}

/// One set of saves: its picture, whose it is, how many and how recent, and its one button.
fn save_tile(ui: &mut egui::Ui, l: &str, width: f32, slot: Slot, s: &Saves) -> Option<Press> {
    let main = s.main == slot;
    let there = s.there[slot as usize].as_ref();
    let found = s.newest(slot);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 252.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 18.0, SUNSET_PANEL);
    cover(ui, rect, 118.0, 18.0, slot, found.is_none() && slot != Slot::Sunline || s.gone(slot));
    if main {
        ui.painter().rect_stroke(rect, 18.0, Stroke::new(2.0_f32, SUNSET_ACTION));
    }
    let p = ui.painter().with_clip_rect(rect.shrink(6.0));
    let (x, side) = side_of(l, rect);
    let (far, far_side) = if l == "ar" { (rect.left() + 16.0, egui::Align2::LEFT_CENTER) } else { (rect.right() - 16.0, egui::Align2::RIGHT_CENTER) };
    p.text(egui::pos2(x, rect.top() + 139.0), side, slot.name(), heavy(19.0), TEXT);
    let (state, color) = match slot {
        Slot::Sunline => (tr(l, "Its own", "حفظ مستقل"), QUIET),
        _ if there.is_some() && main => (tr(l, "Linked", "مرتبط"), READY_GREEN),
        _ if there.is_some() => (tr(l, "On this PC", "موجود على جهازك"), READY_GREEN),
        _ if s.gone(slot) => (tr(l, "Removed", "محذوف من جهازك"), SUNSET_PEACH),
        _ => (tr(l, "Not here", "غير موجود"), QUIET),
    };
    // In a small window there is no room beside the name: what the button says is enough, and "removed" goes below.
    let narrow = rect.width() < 230.0;
    let state = if narrow && slot != Slot::Sunline && !main { String::new() } else { state };
    let state = p.text(egui::pos2(far, rect.top() + 140.0), far_side, state, egui::FontId::proportional(13.5), color);
    if main && there.is_some() {
        draw_icon(&p, egui::pos2(if l == "ar" { state.right() + 13.0 } else { state.left() - 13.0 }, state.center().y), Icon::Link, READY_GREEN);
    }
    let line = match found {
        Some(_) if narrow && s.gone(slot) => tr(l, "Removed, still kept here", "محذوف، وحفظك باقٍ هنا"),
        Some(f) if narrow => tr(l, &files_en(f.slots), &files_ar(f.slots)),
        Some(f) if s.gone(slot) => tr(l, &format!("Still kept here, {}", files_en(f.slots)), &format!("حفظك باقٍ هنا، {}", files_ar(f.slots))),
        Some(f) => tr(l, &format!("{}, {}", files_en(f.slots), ago(f.newest, false)), &format!("{}، {}", files_ar(f.slots), ago(f.newest, true))),
        None if slot == Slot::Sunline => tr(l, "Nothing saved yet", "لا يوجد حفظ بعد"),
        None if s.looking => tr(l, "Looking on this PC…", "يجري البحث في جهازك…"),
        None => tr(l, "No saves were found", "لم يُعثر على حفظ"),
    };
    p.text(egui::pos2(x, rect.top() + 167.0), side, line, egui::FontId::proportional(14.0), QUIET);
    if let Some(f) = found {
        let at = stamp(f.newest);
        let folder = there.and_then(|f| f.saves.ancestors().nth(2)).map(|d| format!("\n{}", d.display())).unwrap_or_default();
        response.on_hover_text(format!("{} {}{folder}", at.get(..10).unwrap_or(&at), at.get(11..16).unwrap_or("").replace('-', ":")));
    }

    let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(rect)); // The button does not move the next tile.
    let foot = foot_of(rect);
    if s.busy == Some(slot) {
        ui.put(foot, egui::Spinner::new().size(22.0));
    } else if main {
        p.text(foot.center(), egui::Align2::CENTER_CENTER, tr(l, "✔  You play with it now", "✔  تلعب به الآن"), heavy(15.0), Color32::from_rgb(255, 179, 173));
    } else if found.is_some() {
        let button = egui::Button::new(bold(tr(l, "Play with it", "العب به"), 15.0).color(Color32::from_rgb(255, 179, 173))).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, SUNSET_ACTION)).rounding(20.0);
        if ui.put(foot, button).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            return Some(Press::PlayWith(slot, there.map(|f| f.saves.clone())));
        }
    } else if slot != Slot::Sunline && !s.looking {
        // Somewhere the search does not go: the player points at it.
        if ui.put(foot, egui::Button::new(bold(tr(l, "Choose its folder", "اختر مجلده"), 15.0)).rounding(20.0)).clicked() {
            let picked = rfd::FileDialog::new().pick_folder().and_then(|d| saves::inside(&d));
            return picked.map(|f| Press::PlayWith(slot, Some(f.saves)));
        }
    }
    None
}

/// What the last press did, else what the saves in use mean for the other program.
fn strip(ui: &mut egui::Ui, l: &str, s: &Saves) {
    let name = s.main.name();
    let (icon, text, color) = match &s.said {
        Err(m) => (None, m.clone(), SUNSET_PEACH),
        Ok(m) if !m.is_empty() => (None, m.clone(), READY_GREEN),
        _ if s.main == Slot::Sunline => return,
        _ if s.gone(s.main) => (None, tr(l, &format!("{name} is no longer on this PC. Your saves are kept here, and you go on with them."), &format!("{name} محذوف من جهازك. حفظك محفوظ هنا وتكمل به كالمعتاد.")), TEXT),
        _ => (Some(Icon::Link), tr(l, &format!("Sunline and {name} share these saves: what you play in one goes on in the other."), &format!("Sunline و{name} على حفظ واحد: ما تلعبه في أي منهما تكمله في الآخر.")), TEXT),
    };
    egui::Frame::none().fill(SUNSET_PANEL).rounding(14.0).inner_margin(egui::Margin::symmetric(18.0, 9.0)).show(ui, |ui| {
        row(ui, l, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(icon) = icon {
                let (spot, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                draw_icon(ui.painter(), spot.center(), icon, READY_GREEN);
            }
            ui.label(RichText::new(text).size(14.5).color(color));
        });
    });
    ui.add_space(6.0);
}

/// The earlier times to go back to, each with what it was kept for. Going back is asked about first, in its own row.
fn past_card(ui: &mut egui::Ui, l: &str, s: &Saves) -> Option<Press> {
    let mut press = None;
    let asked = egui::Id::new("saves: go back to");
    let rtl = l == "ar";
    card(ui, "", |ui| {
        let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 58.0), egui::Sense::hover());
        let (x, side, far) = if rtl { (head.right(), egui::Align2::RIGHT_CENTER, head.left()) } else { (head.left(), egui::Align2::LEFT_CENTER, head.right()) };
        ui.painter().text(egui::pos2(x, head.top() + 15.0), side, tr(l, "Go back to an earlier time", "ارجع إلى وقت سابق"), heavy(17.0), TEXT);
        let about = tr(l, "Sunline keeps your progress by itself before any change. If something is lost, choose the time you want.", "يحفظ Sunline تقدّمك وحده قبل أي تغيير. إذا ضاع منك شيء، اختر الوقت الذي تريده.");
        ui.painter().with_clip_rect(head).text(egui::pos2(x, head.top() + 44.0), side, about, egui::FontId::proportional(13.5), QUIET);
        let place = |row: egui::Rect, from: f32, wide: f32| egui::Rect::from_center_size(egui::pos2(if rtl { far + from + wide / 2.0 } else { far - from - wide / 2.0 }, row.center().y), egui::vec2(wide, 36.0));
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(head));
        if over.put(place(egui::Rect::from_min_size(head.min, egui::vec2(head.width(), 32.0)), 0.0, 150.0).shrink2(egui::vec2(0.0, 2.0)), egui::Button::new(RichText::new(tr(l, "Keep it now", "احفظ تقدّمي الآن")).size(14.0)).rounding(12.0)).clicked() {
            press = Some(Press::Keep);
        }
        ui.add_space(4.0);
        if s.past.is_empty() {
            ui.label(RichText::new(tr(l, "Nothing kept yet.", "لا يوجد شيء محفوظ بعد.")).size(14.0).color(QUIET));
        }
        let now: String = ui.data(|d| d.get_temp(asked)).unwrap_or_default();
        for p in &s.past {
            let id = format!("{} {} {}", p.when, p.slot.name(), p.why);
            let ask = id == now;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), if ask { 60.0 } else { 46.0 }), egui::Sense::hover());
            let mut over = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let name = p.slot.name();
            if ask {
                ui.painter().rect_filled(rect.expand2(egui::vec2(12.0, 0.0)), 12.0, SUNSET_SELECTED);
                ui.painter().text(egui::pos2(x, rect.center().y - 11.0), side, tr(l, &format!("Take {name}'s saves back to {}?", when("en", &p.when)), &format!("هل يرجع حفظ {name} إلى {}؟", when_ar(&p.when))), heavy(15.0), TEXT);
                ui.painter().text(egui::pos2(x, rect.center().y + 12.0), side, tr(l, "Your progress now is kept first, and you can return to it.", "يُحفظ تقدّمك الحالي أولًا، ويمكنك العودة إليه."), egui::FontId::proportional(13.5), TEXT);
                let no = over.put(place(rect, 0.0, 74.0), egui::Button::new(RichText::new(tr(l, "Cancel", "إلغاء")).size(14.5)).frame(false)).clicked();
                let yes = over.put(place(rect, 80.0, 112.0), egui::Button::new(bold(tr(l, "Yes, go back", "نعم، ارجع"), 14.5).color(SUNSET_BG)).fill(SUNSET_ACTION).rounding(18.0)).clicked();
                if yes {
                    press = Some(Press::Back(p.clone()));
                }
                if yes || no {
                    ui.data_mut(|d| d.insert_temp(asked, String::new()));
                }
                continue;
            }
            ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0_f32, Color32::from_rgb(51, 38, 74)));
            let step = |by: f32| if rtl { x - by } else { x + by };
            draw_icon(ui.painter(), egui::pos2(step(10.0), rect.center().y), icon_of(p.slot), SUNSET_PEACH);
            ui.painter().text(egui::pos2(step(32.0), rect.center().y), side, if rtl { tr(l, "", &when_ar(&p.when)) } else { when(l, &p.when) }, heavy(14.5), TEXT);
            let (en, ar) = why(p);
            ui.painter().with_clip_rect(rect).text(egui::pos2(step(176.0), rect.center().y), side, tr(l, &format!("{name}, {en}"), &format!("{name}، {ar}")), egui::FontId::proportional(14.0), QUIET);
            let button = egui::Button::new(RichText::new(tr(l, "Go back", "ارجع إلى هنا")).size(14.0)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, Color32::from_rgb(91, 72, 120))).rounding(17.0);
            if over.put(place(rect, 0.0, 116.0).shrink2(egui::vec2(0.0, 2.0)), button).clicked() {
                ui.data_mut(|d| d.insert_temp(asked, id));
            }
        }
    });
    press
}

/// What an earlier set was kept for.
fn why(p: &Past) -> (String, String) {
    let name = p.slot.name();
    let (en, ar) = match p.why.as_str() {
        "manual" => ("kept by you", "حفظته بنفسك"),
        "engine" => ("before a new engine", "قبل محرك جديد"),
        "build" => ("before a build", "قبل البناء"),
        "arabic" => ("before a change to the translation", "قبل تغيير التعريب"),
        "restore" => ("before going back in time", "قبل الرجوع إلى وقت سابق"),
        "choice" => ("the one you did not choose", "الحفظ الذي لم تختره"),
        "link" => return (format!("before what you played in {name}"), format!("قبل ما لعبته في {name}")),
        "play" => ("before what you played in Sunline", "قبل ما لعبته في Sunline"),
        _ => ("kept before a change", "قبل تغيير"),
    };
    (en.into(), ar.into())
}

/// An Arabic count: one, two, 3 to 10, and the rest.
fn count(n: u64, one: &str, two: &str, few: &str, many: &str) -> String {
    match n {
        1 => one.into(),
        2 => two.into(),
        _ if (3..=10).contains(&(n % 100)) => format!("{n} {few}"),
        _ => format!("{n} {many}"),
    }
}

fn files_ar(n: usize) -> String {
    count(n as u64, "ملف حفظ واحد", "ملفا حفظ", "ملفات حفظ", "ملف حفظ")
}

fn files_en(n: usize) -> String {
    if n == 1 { "1 save".into() } else { format!("{n} saves") }
}

/// How long ago, while it is still today's news; the day after that.
fn ago(t: SystemTime, ar: bool) -> String {
    let s = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match (s, ar) {
        (0..=59, true) => "الآن".into(),
        (0..=59, false) => "just now".into(),
        (60..=3599, true) => format!("قبل {}", count(s / 60, "دقيقة", "دقيقتين", "دقائق", "دقيقة")),
        (60..=3599, false) => format!("{} min ago", s / 60),
        (3600..=43199, true) => format!("قبل {}", count(s / 3600, "ساعة", "ساعتين", "ساعات", "ساعة")),
        (3600..=43199, false) => format!("{} h ago", s / 3600),
        (_, true) => when_ar(&stamp(t)),
        (_, false) => when("en", &stamp(t)),
    }
}

fn when_ar(at: &str) -> String {
    when("ar", at)
}

/// A time as `stamp` writes it, said short: today, yesterday or the date, and the hour. Not turned for drawing yet.
fn when(l: &str, at: &str) -> String {
    let ar = l == "ar";
    let part = |a: usize, b: usize| at.get(a..b).and_then(|t| t.parse::<usize>().ok());
    let (Some(month), Some(day), Some(hour), Some(minute)) = (part(5, 7), part(8, 10), part(11, 13), part(14, 16)) else { return at.to_owned() };
    let clock = format!("{}:{minute:02} {}", (hour + 11) % 12 + 1, match (ar, hour < 12) { (true, true) => "ص", (true, false) => "م", (false, true) => "AM", (false, false) => "PM" });
    let now = SystemTime::now();
    let same = |t: SystemTime| stamp(t).get(..10) == at.get(..10);
    if same(now) {
        return format!("{} {clock}", if ar { "اليوم" } else { "Today" });
    }
    if same(now - Duration::from_secs(86_400)) {
        return format!("{} {clock}", if ar { "أمس" } else { "Yesterday" });
    }
    const AR: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = (month + 11) % 12;
    if ar { format!("{day} {} {clock}", AR[month]) } else { format!("{} {day}, {clock}", EN[month]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_counts_read_well() {
        assert_eq!(when_ar("2020-12-24 18-15-09"), "24 ديسمبر 6:15 م");
        assert_eq!(when("en", "2020-01-02 00-05-09"), "Jan 2, 12:05 AM");
        assert_eq!(when_ar("2020-01-02 12-00-00"), "2 يناير 12:00 م");
        assert_eq!(when_ar("not a time"), "not a time");
        assert_eq!([1, 2, 3, 10, 11, 25, 103].map(files_ar), ["ملف حفظ واحد", "ملفا حفظ", "3 ملفات حفظ", "10 ملفات حفظ", "11 ملف حفظ", "25 ملف حفظ", "103 ملفات حفظ"]);
        assert_eq!(ago(SystemTime::now() - Duration::from_secs(7300), true), "قبل ساعتين");
        assert_eq!(ago(SystemTime::now() - Duration::from_secs(300), false), "5 min ago");
    }
}
