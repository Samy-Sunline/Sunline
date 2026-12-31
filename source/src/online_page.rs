//! The Online page: everyone in the server on one horizon, a sun each (lit in the game, in the dusk while they wait), what
//! the server plays under it, and one button beside Play's place that does the page's work. Host, Join, and the public
//! servers.

use super::*;
use egui::{pos2, vec2, Align2, Id, Rect, Sense};
use graphics_page::{beside_play, control, fact, far, key_caps, list, mix, paragraph, part, plain, put, shade, sky_band, strong, sun, sunline, switch, views, width, Choice};
use graphics_page::{EDGE, EMBER, PALE, POINTED, SUN, WARNING, WELL};

const HEAD: Color32 = Color32::from_rgb(255, 201, 172);
const SOFT: Color32 = Color32::from_rgb(191, 180, 205);
const LINE: Color32 = Color32::from_rgb(78, 60, 102);
/// Friends kept: with the place for a new one, the eight of the horizon.
const FRIENDS: usize = 7;

const AMOUNTS: [Choice; 5] = [("0", "None", "بدون"), ("25", "Few", "قليل"), ("50", "Half", "النصف"), ("75", "Many", "كثير"), ("100", "Full", "كامل")];
const MODES: [Choice; 2] = [("free", "Free roam", "تجول حر"), ("story", "Story missions", "مهام القصة")];
const FIGHTS: [Choice; 2] = [("ask", "After /pvp", "لمن يكتب \u{200E}/pvp"), ("all", "Open to all", "للجميع")];
const MAPS: [Choice; 2] = [("own", "As each save", "كحفظ كل لاعب"), ("open", "All open", "مكشوفة")];

/// Someone joined before: a Steam code never changes, so one press joins them again.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Friend {
    code: String,
    name: String,
    password: String,
    /// The last time, in seconds since 1970.
    last: u64,
}

/// What the page keeps while Sunline is open.
#[derive(Default)]
pub(crate) struct View {
    /// 0 host, 1 join, 2 the public servers.
    pub(crate) tab: usize,
    /// The server, while this Sunline hosts.
    pub(crate) host: Arc<Mutex<online::Host>>,
    /// The lobby this Sunline is in, and its way through Steam (as host or joiner).
    lobby: Option<online::Lobby>,
    steam: Option<steamnet::Bridge>,
    /// Joining through Steam: the lobby starts once the bridge has its local port.
    waits: bool,
    /// The friend joined now is among the friends.
    met: bool,
    /// What went wrong, said beside the button.
    note: Option<Words>,
    /// The option under the mouse now, for the bar.
    pointed: &'static str,
    /// A new online save's name, while it is written.
    new_save: Option<String>,
    /// What this page last put in the clipboard.
    copied: String,
    public: Arc<Mutex<online::PublicList>>,
    find: String,
    filter: usize,
    /// The public server chosen, by its address, and the password written for it.
    pick: String,
    password: String,
}

/// A line and the smaller one under it, ready to draw.
type Words = (String, String);

/// What goes on now, from the threads that know it.
struct Now {
    hosting: bool,
    /// In a friend's lobby, or on the way to it.
    joined: bool,
    lobby: online::LobbyView,
    steam: steamnet::View,
    router: online::Router,
}

/// Where a player stands on the horizon.
#[derive(PartialEq)]
enum Place {
    Playing,
    Waiting,
    Empty,
    Nobody,
}

struct Seat {
    place: Place,
    name: String,
    sub: String,
    lit_sub: bool,
}

impl App {
    fn online_now(&self) -> Now {
        let (hosting, router) = {
            let mut h = self.net.host.lock().unwrap();
            (h.running(), h.router.clone())
        };
        Now {
            hosting,
            joined: !hosting && (self.net.lobby.is_some() || self.net.waits),
            lobby: self.net.lobby.as_ref().map(|lb| lb.view.lock().unwrap().clone()).unwrap_or_default(),
            steam: self.net.steam.as_ref().map(|b| b.view.lock().unwrap().clone()).unwrap_or_default(),
            router,
        }
    }

    /// What came since the last frame: Steam's answer, the lobby's, a server that stopped by itself.
    fn online_news(&mut self, ctx: &egui::Context) -> Now {
        let l = self.s.lang.clone();
        let now = self.online_now();
        if self.net.tab == 0 && now.joined {
            let why = self.net.host.lock().unwrap().ended.clone();
            self.online_leave();
            self.net.note = Some((tr(&l, "The server stopped", "توقف السيرفر"), why));
        } else if now.hosting {
            // The code is in the clipboard as soon as there is one.
            if !now.steam.code.is_empty() && self.net.copied.is_empty() {
                self.copy(ctx, &now.steam.code);
            }
        } else if self.net.waits && !now.steam.error.is_empty() {
            self.online_leave();
            self.net.note = Some((tr(&l, "Open Steam and sign in, then join again", "افتح Steam وسجّل الدخول، ثم ادخل من جديد"), now.steam.error));
        } else if self.net.waits && !now.steam.local.is_empty() {
            self.net.waits = false;
            self.net.lobby = Some(online::lobby_join(&now.steam.local, &self.s.online_name, &self.s.online_join_password, ctx));
        } else if now.joined && now.lobby.error == "password" {
            self.online_leave();
            self.net.note = Some((tr(&l, "The password is wrong", "كلمة السر خاطئة"), tr(&l, "Write it under the code, then join again.", "اكتبها تحت الكود، ثم ادخل من جديد.")));
        } else if now.joined && now.lobby.answered && !self.net.met {
            self.net.met = true;
            let last = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
            befriend(&mut self.s.online_friends, Friend { code: self.s.online_join.trim().to_owned(), name: now.lobby.host, password: self.s.online_join_password.clone(), last });
        } else {
            return now;
        }
        // (The bar under the page was drawn before this.)
        ctx.request_repaint();
        self.online_now()
    }

    fn copy(&mut self, ctx: &egui::Context, text: &str) {
        ctx.copy_text(text.to_owned());
        self.net.copied = text.to_owned();
    }

    fn online_rules(&self) -> online::Rules {
        let s = &self.s;
        online::Rules { story: s.online_story, police: s.online_police, people: s.online_people, traffic: s.online_traffic, shared: s.online_shared, pvp: s.online_pvp, map: s.online_map }
    }

    fn online_host(&mut self, ctx: &egui::Context) {
        self.net.copied.clear();
        self.net.note = match online::start(&self.net.host, &self.s.online_name, &self.s.online_password, self.online_rules(), ctx) {
            Ok(()) => {
                self.net.steam = Some(steamnet::host(online::PORT, ctx));
                self.net.lobby = Some(online::lobby_join(&format!("127.0.0.1:{}", online::PORT), &self.s.online_name, &self.s.online_password, ctx));
                None
            }
            Err(e) => Some((tr(&self.s.lang, "The server did not start", "لم يعمل السيرفر"), online_error(&self.s.lang, &e))),
        };
    }

    fn online_join(&mut self, ctx: &egui::Context) {
        self.net.note = None;
        self.net.met = false;
        if let Some(code) = steamnet::parse_code(&self.s.online_join) {
            self.net.steam = Some(steamnet::join(code, ctx));
            self.net.waits = true;
        } else {
            self.net.lobby = Some(online::lobby_join(&self.s.online_join, &self.s.online_name, &self.s.online_join_password, ctx));
        }
    }

    /// Out of the lobby; the server stops when it is this Sunline's.
    fn online_leave(&mut self) {
        self.net.lobby = None;
        self.net.steam = None;
        self.net.waits = false;
        self.net.note = None;
        online::stop(&self.net.host);
    }

    /// Plays joined to `server`, as its host chose.
    fn online_play(&mut self, server: &str, story: bool, police: bool, password: String, ctx: &egui::Context) {
        let bad = self.checks();
        if !bad.is_empty() {
            self.net.note = Some((tr(&self.s.lang, "The game cannot start yet", "لا يمكن تشغيل اللعبة بعد"), joined(&self.s.lang, bad)));
            return;
        }
        self.net.note = None;
        self.s.online_server = online::address(server);
        self.s.online_password_now = password;
        self.s.online_story_now = story;
        self.s.online_police_now = story || police;
        self.start(ctx.clone());
        self.s.online_server.clear();
    }

    /// The button's name, and why it cannot be pressed yet.
    fn online_step(&self, now: &Now) -> (String, Option<Words>) {
        let l = &self.s.lang;
        let say = |en: &str, ar: &str| tr(l, en, ar);
        let typed = self.s.online_join.trim();
        let unnamed = self.s.online_name.trim().is_empty().then(|| (say("Write your name first", "اكتب اسمك أولًا"), say("At the top of the page, in English letters.", "في أعلى الصفحة، بالأحرف الإنجليزية.")));
        match self.net.tab {
            0 if now.hosting => (say("Play on my server", "العب على سيرفري"), None),
            0 => (say("Start hosting", "ابدأ الاستضافة"), unnamed),
            1 if now.joined => (say("Start playing", "ابدأ اللعب"), if !now.lobby.error.is_empty() {
                Some((say("No answer from the server", "السيرفر لا يستجيب"), now.lobby.error.clone()))
            } else if !now.lobby.answered {
                Some((say("Connecting…", "جارٍ الاتصال…"), String::new()))
            } else {
                None
            }),
            1 => (say("Join them", "ادخل عنده"), unnamed.or_else(|| {
                if typed.is_empty() {
                    let line = if self.s.online_friends.is_empty() { String::new() } else { say("Or press their sun above.", "أو اضغط شمسه في الأعلى.") };
                    Some((say("Paste your friend's code", "الصق كود صديقك"), line))
                } else if half_code(typed) {
                    Some((say("The code is not whole", "الكود غير مكتمل"), say("A Steam code has 17 digits and starts with 7656119.", "كود Steam من 17 رقمًا، ويبدأ بـ7656119.")))
                } else {
                    None
                }
            })),
            _ => (say("Join the server", "ادخل السيرفر"), unnamed.or_else(|| {
                let Some(sv) = self.picked_server() else { return Some((say("Choose a server", "اختر سيرفرًا"), String::new())) };
                if !sv.takes_us() {
                    Some((typed_text(&sv.name), say("Newer than your version: it does not let you in", "أحدث من إصدارك فلا يُدخلك")))
                } else if sv.players >= sv.max {
                    Some((typed_text(&sv.name), say("It is full now", "ممتلئ الآن")))
                } else if sv.locked && self.net.password.is_empty() {
                    Some((typed_text(&sv.name), say("Write its password in the page", "اكتب كلمة سره في الصفحة")))
                } else {
                    None
                }
            })),
        }
    }

    fn online_go(&mut self, now: &Now, ctx: &egui::Context) {
        let rules = if now.hosting { self.online_rules() } else { now.lobby.rules };
        match self.net.tab {
            0 if now.hosting => self.online_play(&format!("127.0.0.1:{}", online::PORT), rules.story, rules.police, self.s.online_password.clone(), ctx),
            0 => self.online_host(ctx),
            1 if now.joined => {
                let to = if now.steam.local.is_empty() { self.s.online_join.clone() } else { now.steam.local.clone() };
                self.online_play(&to, rules.story, rules.police, self.s.online_join_password.clone(), ctx);
            }
            1 => self.online_join(ctx),
            _ => {
                if let Some(sv) = self.picked_server() {
                    let password = if sv.locked { self.net.password.clone() } else { String::new() };
                    self.online_play(&sv.addr, false, false, password, ctx);
                }
            }
        }
    }

    /// In Play's place: the page's one button.
    pub(crate) fn online_button(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let now = self.online_now();
        let (name, stop) = self.online_step(&now);
        if main_button(ui, stop.is_none(), name, vec2(180.0, 44.0)).clicked() {
            self.online_go(&now, ctx);
        }
    }

    /// Beside it: the way back, and (`say`: nothing else is said there) what is missing, what the option under the mouse
    /// does, or what the button starts.
    pub(crate) fn online_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, say: bool) {
        let l = self.s.lang.clone();
        let now = self.online_now();
        let words = beside_play(ui, &l, |ui| {
            if now.hosting || now.joined {
                if quiet_button(ui, if now.hosting { tr(&l, "Stop hosting", "أوقف الاستضافة") } else { tr(&l, "Leave", "اخرج") }, 36.0).clicked() {
                    self.online_leave();
                }
            } else if self.s.ready_to_play() && quiet_button(ui, tr(&l, "Play alone", "العب وحدك"), 36.0).clicked() {
                self.start(ctx.clone());
            }
        });
        if !say || words.width() < 120.0 {
            return;
        }
        let (color, (head, line)) = if let Some(note) = self.net.note.clone() {
            (WARNING, note)
        } else if let Some(stop) = self.online_step(&now).1 {
            (if self.s.online_name.trim().is_empty() { SUNSET_PEACH } else { TEXT }, stop)
        } else {
            (TEXT, self.told(&l).unwrap_or_else(|| self.online_sum(&l, &now)))
        };
        let up = if line.is_empty() { 0.0 } else { 10.0 };
        put(ui, &l, words.translate(vec2(0.0, -up)), head, strong(14.5), color);
        put(ui, &l, words.translate(vec2(0.0, 11.0)), line, plain(13.0), SOFT);
    }

    /// What the page stands at, in a line and the one under it.
    fn online_sum(&self, l: &str, now: &Now) -> Words {
        if self.net.tab == 2 {
            return self.picked_server().map(|sv| (typed_text(&sv.name), tr(l, &format!("{} of {} players", sv.players, sv.max), &format!("{} من {} لاعب", sv.players, sv.max)))).unwrap_or_default();
        }
        let server = |of: &str| tr(l, &format!("{of}'s server"), &format!("سيرفر {of}"));
        if now.hosting {
            let (en, ar) = crowd(&now.lobby);
            return (server(self.s.online_name.trim()), tr(l, &en, &ar));
        }
        if now.joined {
            return (server(&now.lobby.host), tr(l, mode(&now.lobby.rules).0, mode(&now.lobby.rules).1));
        }
        if self.net.tab == 1 {
            let to = self.s.online_join.trim();
            return (tr(l, "Ready to join", "جاهز للدخول"), if steamnet::parse_code(to).is_some() { to.to_owned() } else { online::address(to) });
        }
        let r = self.online_rules();
        let (world, fights) = (world(&r, true), fights(&r));
        let people = if r.people + r.traffic == 0 { tr(l, world.0.as_str(), world.1.as_str()) } else { tr(l, &format!("People and cars: {}", world.0), &format!("الناس والسيارات: {}", world.1)) };
        (tr(l, mode(&r).0, mode(&r).1), joined(l, vec![people, tr(l, &format!("Fighting: {}", fights.0), &format!("القتال: {}", fights.1))]))
    }

    /// The option under the mouse: its name and what it does.
    fn told(&self, l: &str) -> Option<Words> {
        let s = &self.s;
        let half = ("Half works best when they are the same for everyone.", "النصف هو الأنسب إذا كانت مشتركة.");
        let (name, text) = match self.net.pointed {
            "mode" => (("Mode", "النوع"), if s.online_story { ("Everyone plays their own missions, and you see each other.", "كل لاعب يلعب مهامه وحده، وترون بعضكم.") } else { ("Everyone starts at the same place, with no missions.", "يبدأ الجميع في المكان نفسه، بلا مهام.") }),
            "police" => (("Police", "الشرطة"), ("They chase you in free roam.", "تطاردكم في التجول الحر.")),
            "pvp" => (("Fighting", "القتال"), if s.online_pvp { ("Any player can hurt any other.", "أي لاعب يقدر يضرب أي لاعب.") } else { ("Only between players who typed /pvp in the chat.", "فقط بين من كتبوا \u{200E}/pvp في الدردشة.") }),
            "map" => (("Map", "الخريطة"), if s.online_map { ("No fog on the map for anyone.", "بلا ضباب على الخريطة للجميع.") } else { ("As far as each player has opened it.", "كما كشفها كل لاعب في حفظه.") }),
            "people" => (("People", "الناس"), half),
            "cars" => (("Cars", "السيارات"), half),
            "shared" => (("The same for everyone", "مشتركة بين الجميع"), if s.online_shared { ("Everyone sees the same people, cars and trains.", "يرى الجميع الناس والسيارات والقطارات نفسها.") } else { ("Each player has their own, and the others do not see them.", "لكل لاعب ناسه وسياراته، ولا يراها غيره.") }),
            "password" => (("Password", "كلمة السر"), ("Empty: anyone with the code can join.", "فارغة: يدخل كل من معه الكود.")),
            "save" => (("Your online save", "حفظك في الأونلاين"), ("A new copy each time, or a named save you go on with.", "نسخة جديدة كل مرة، أو حفظ باسمه تكمل عليه.")),
            _ => return None,
        };
        Some((tr(l, name.0, name.1), tr(l, text.0, text.1)))
    }

    /// The page: its title with the player's name and the three views, then the view in the height that is left.
    pub(crate) fn online_card(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        let l = self.s.lang.clone();
        let pointed = std::mem::take(&mut self.net.pointed);
        let bottom = ui.max_rect().bottom();
        // On a very wide window the page stays together, in the middle.
        let side = ((ui.available_width() - 1240.0) / 2.0).max(0.0);
        egui::Frame::none().inner_margin(egui::Margin::symmetric(side, 0.0)).show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| ui.add_enabled_ui(!running, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if !online::ready() {
                    page_title(ui, tr(&l, "Online", "الأونلاين"), None);
                    ui.label(RichText::new(words(ui, &l, "The online files are not in Sunline's online folder: download Sunline again and extract all of it.", "ملفات الأونلاين غير موجودة في مجلد online الخاص بـSunline: نزّل Sunline من جديد وفك الملف كاملًا.")).color(WARNING));
                    return;
                }
                let now = self.online_news(ctx);
                self.online_header(ui, &l, &now);
                ui.add_space(12.0);
                if self.net.tab == 2 {
                    self.public_servers(ui, &l, bottom, ctx);
                    return;
                }
                let small = ui.available_width() < 760.0;
                let room = bottom - ui.cursor().top();
                self.scene(ui, &l, &now, if small { 156.0 } else { (room - 12.0 - 7.0 * 46.0 - 24.0).clamp(156.0, 260.0) }, ctx);
                ui.add_space(12.0);
                if small {
                    for side in 0..2 {
                        egui::Frame::none().fill(SUNSET_PANEL).rounding(14.0).inner_margin(egui::Margin::symmetric(16.0, 8.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            self.panel(ui, &l, &now, side, 40.0, ctx);
                        });
                        ui.add_space(10.0);
                    }
                    return;
                }
                let tall = ((bottom - ui.cursor().top() - 26.0) / 7.0).clamp(40.0, 46.0);
                let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0 * tall + 24.0), Sense::hover());
                let half = (area.width() - 10.0) / 2.0;
                for side in 0..2 {
                    let card = part(&l, area, side as f32 * (half + 10.0), side as f32 * (half + 10.0) + half);
                    ui.painter().rect_filled(card, 14.0, SUNSET_PANEL);
                    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(16.0, 12.0))).layout(egui::Layout::top_down(egui::Align::Min)));
                    self.panel(&mut inside, &l, &now, side, tall, ctx);
                }
            }));
        });
        if self.net.pointed != pointed {
            ctx.request_repaint();
        }
    }

    fn online_header(&mut self, ui: &mut egui::Ui, l: &str, now: &Now) {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        let small = line.width() < 760.0;
        let busy = now.hosting || now.joined;
        let title = put(ui, l, line, tr(l, "Online", "الأونلاين"), strong(26.0), TEXT);
        let names = [tr(l, "Host", "استضافة"), tr(l, "Join", "انضمام"), tr(l, "Public servers", "سيرفرات عامة")];
        let (wide, pressed) = ui.scope(|ui| {
            if busy {
                ui.disable();
            }
            views(ui, l, line, if small { 22.0 } else { 32.0 }, &names, self.net.tab)
        }).inner;
        if let Some(tab) = pressed {
            self.net.tab = tab;
            self.net.note = None;
        }
        let mut middle = part(l, line, title + 14.0, line.width() - wide - 14.0).shrink2(vec2(0.0, 3.0));
        let named = !self.s.online_name.trim().is_empty();
        // The name, written in its place. (Where the search needs the room it shows only while it is missing.)
        if !(small && self.net.tab == 2 && named) {
            let id = Id::new("online name");
            let hint = tr(l, "Your name", "اكتب اسمك");
            let wide = if named { width(ui, &self.s.online_name, strong(14.5)).max(36.0) } else { width(ui, &hint, strong(14.5)) } + 4.0;
            let chip = part(l, middle, 0.0, wide + 69.0);
            ui.painter().rect(chip.shrink2(vec2(0.0, 1.0)), 17.0, SUNSET_PANEL, box_edge(ui, id, chip, if named { EDGE } else { SUNSET_ACTION }));
            let disc = part(l, chip, 5.0, 29.0).center();
            ui.painter().circle_filled(disc, 12.0, if named { SUN } else { Color32::from_rgb(138, 118, 166) });
            ui.painter().text(disc, Align2::CENTER_CENTER, first(&self.s.online_name), strong(13.0), SUNSET_BG);
            let place = part(l, chip, 37.0, 37.0 + wide);
            if busy {
                put(ui, l, place, self.s.online_name.trim().to_owned(), strong(14.5), TEXT);
            } else {
                draw_icon(&ui.painter().with_clip_rect(chip), part(l, chip, wide + 53.0, wide + 53.0).center(), Icon::Pencil, QUIET);
                let mut name = self.s.online_name.clone();
                if entry(ui, l, id, place, &mut name, hint, strong(14.5), TEXT).on_hover_text(tr(l, "Your name as players see it, in English letters", "اسمك كما يراه اللاعبون، بالأحرف الإنجليزية")).changed() {
                    self.s.online_name = online::name_chars(&name);
                    // The game cannot take other letters: said, not dropped in silence.
                    self.net.note = (self.s.online_name != name).then(|| (tr(l, "English letters and numbers only", "أحرف إنجليزية وأرقام فقط"), tr(l, "20 at most.", "20 حرفًا على الأكثر.")));
                }
            }
            middle = part(l, middle, wide + 83.0, middle.width());
        }
        if self.net.tab == 2 && middle.width() > 110.0 {
            let button = (!self.net.find.is_empty()).then(|| tr(l, "Clear", "مسح"));
            if field(&mut ui.new_child(egui::UiBuilder::new().max_rect(middle)), l, &mut self.net.find, tr(l, "Search by name", "ابحث بالاسم"), button).1 {
                self.net.find.clear();
            }
        }
    }

    /// The horizon with everyone in the server; before joining, the friends joined before, each a press away.
    fn scene(&mut self, ui: &mut egui::Ui, l: &str, now: &Now, tall: f32, ctx: &egui::Context) {
        let small = tall < 200.0;
        let lit = now.hosting || now.joined;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
        let horizon = rect.bottom() - if small { 68.0 } else { 84.0 };
        let air = Rect::from_min_max(rect.min, pos2(rect.right(), horizon));
        let over = shade(ui.ctx(), if lit { "air lit" } else { "air" }, [4, 160], |_, v| mix(if lit { [(43, 22, 64), (109, 42, 102), (201, 82, 124)] } else { [(33, 22, 47), (53, 33, 74), (77, 43, 90)] }, v));
        egui::Image::new((over.id(), air.size())).rounding(egui::Rounding { nw: 14.0, ne: 14.0, ..Default::default() }).paint_at(ui, air);
        let sea = Rect::from_min_max(pos2(rect.left(), horizon), rect.max);
        let under = shade(ui.ctx(), if lit { "sea lit" } else { "sea" }, [4, 96], |_, v| if lit { Color32::from_rgb(122, 51, 99).lerp_to_gamma(Color32::from_rgb(43, 22, 64), v) } else { Color32::from_rgb(58, 35, 73).lerp_to_gamma(Color32::from_rgb(33, 22, 47), v) });
        egui::Image::new((under.id(), sea.size())).rounding(egui::Rounding { sw: 14.0, se: 14.0, ..Default::default() }).paint_at(ui, sea);

        let me = online::name_chars(&self.s.online_name).trim().to_owned();
        let friends = self.net.tab == 1 && !now.joined;
        let mut seats: Vec<Seat> = if friends {
            let mut all: Vec<Seat> = self.s.online_friends.iter().take(FRIENDS).map(|f| Seat { place: Place::Waiting, name: f.name.clone(), sub: days(l, f.last), lit_sub: false }).collect();
            all.push(Seat { place: Place::Empty, name: tr(l, "New friend", "صديق جديد"), sub: tr(l, "by the code", "بالكود"), lit_sub: false });
            all
        } else {
            people(&now.lobby, &me).into_iter().map(|(name, playing)| {
                let sub = if name == me { ("you", "أنت") } else if name == now.lobby.host { ("the host", "المستضيف") } else if playing { ("in the game", "داخل اللعبة") } else { ("waiting", "ينتظر") };
                Seat { place: if playing { Place::Playing } else { Place::Waiting }, sub: tr(l, sub.0, sub.1), name, lit_sub: playing }
            }).collect()
        };
        let there = seats.len();
        seats.resize_with(8, || Seat { place: if friends { Place::Nobody } else { Place::Empty }, name: String::new(), sub: String::new(), lit_sub: false });

        let row = rect.shrink2(vec2(8.0, 0.0));
        let each = row.width() / 8.0;
        let r = if small { 20.0 } else { 31.0 };
        let mut join = None;
        for (i, seat) in seats.into_iter().enumerate() {
            if seat.place == Place::Nobody {
                continue;
            }
            let cell = part(l, row, i as f32 * each, (i + 1) as f32 * each);
            let x = cell.center().x;
            // A friend, or the place for a new one: the whole of it is a button.
            let mut pointed = false;
            if friends {
                let place = Rect::from_min_max(pos2(cell.left() + 4.0, horizon - 1.8 * r), pos2(cell.right() - 4.0, rect.bottom() - 6.0));
                let response = ui.interact(place, Id::new(("friend", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                pointed = ui.is_enabled() && ui.rect_contains_pointer(place);
                if pointed {
                    ui.painter().rect(place, 12.0, SUNSET_ACTION.gamma_multiply(0.1), Stroke::new(1.0_f32, SUNSET_ACTION));
                }
                if response.clicked() {
                    join = Some(i);
                }
            }
            let (half, shine, glow) = match seat.place {
                Place::Empty => {
                    let r = if small { 12.0 } else { 17.0 };
                    ui.painter().with_clip_rect(air.intersect(ui.clip_rect())).circle_stroke(pos2(x, horizon - 0.1 * r), r, Stroke::new(1.5_f32, PALE.gamma_multiply(0.45)));
                    (r, PALE, 0.22)
                }
                _ => {
                    // It rises when they go into the game.
                    let playing = seat.place == Place::Playing;
                    let up = ctx.animate_value_with_time(Id::new(("sun", i, &seat.name)), if playing { 2.0 * r + if small { 4.0 } else { 10.0 } } else { 1.36 * r }, 0.6);
                    let bright = playing || pointed;
                    sun(ui, air, pos2(x, horizon - up + r), r, bright, false);
                    let seen = (up / 2.0).min(r);
                    ui.painter().text(pos2(x, horizon - up + seen), Align2::CENTER_CENTER, first(&seat.name), strong(if small { 16.0 } else { 22.0 }), Color32::from_rgb(43, 22, 64));
                    (r, if bright { SUN } else { Color32::from_rgb(181, 138, 166) }, if bright { 0.85 } else { 0.6 })
                }
            };
            for (down, wide) in [(6.0, 1.7 * half), (13.0, half)] {
                ui.painter().rect_filled(Rect::from_center_size(pos2(x, horizon + down), vec2(wide, 2.0)), 1.0, shine.gamma_multiply(glow));
            }
            if !seat.sub.is_empty() {
                let name = if seat.name.is_empty() { tr(l, "Your name", "اسمك") } else { seat.name };
                fitted(ui.painter(), pos2(x, horizon + 29.0), Align2::CENTER_CENTER, name, strong(14.5), TEXT, each - 8.0);
                let (sub, color) = if pointed && i + 1 < there { (tr(l, "join now", "ادخل الآن"), SUN) } else { (seat.sub, if seat.lit_sub { SUN } else { Color32::from_rgb(227, 217, 236) }) };
                fitted(ui.painter(), pos2(x, horizon + 49.0), Align2::CENTER_CENTER, sub, plain(13.0), color, each - 8.0);
            }
            // Forgotten: the small cross, only while the friend is pointed at.
            if pointed && i + 1 < there {
                let cross = Rect::from_center_size(pos2(cell.right() - 15.0, horizon - 1.8 * r + 11.0), vec2(20.0, 20.0));
                let response = ui.interact(cross, Id::new(("forget", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr(l, "Take this friend off the list", "أزل هذا الصديق من القائمة"));
                let color = if response.hovered() { TEXT } else { QUIET };
                for d in [vec2(3.5, 3.5), vec2(3.5, -3.5)] {
                    ui.painter().line_segment([cross.center() - d, cross.center() + d], Stroke::new(1.6_f32, color));
                }
                if response.clicked() {
                    self.s.online_friends.remove(i);
                    join = None;
                }
            }
        }
        match join {
            Some(i) if i + 1 == there => ui.memory_mut(|m| m.request_focus(Id::new("online code"))),
            Some(i) => {
                let f = &self.s.online_friends[i];
                (self.s.online_join, self.s.online_join_password) = (f.code.clone(), f.password.clone());
                if me.is_empty() {
                    ui.memory_mut(|m| m.request_focus(Id::new("online name")));
                } else {
                    self.online_join(ctx);
                }
            }
            None => {}
        }

        let (head, line) = match (self.net.tab, lit) {
            (0, false) => (("Your server is ready to start".to_owned(), "سيرفرك جاهز للبدء".to_owned()), ("Start hosting, then send your friends the code. If Windows asks about the network, choose Allow.", "ابدأ الاستضافة ثم أرسل الكود لأصدقائك. وإذا سألك ويندوز عن الشبكة، فاختر السماح.")),
            (0, true) => (("Your server is on".to_owned(), "سيرفرك يعمل".to_owned()), if !now.steam.error.is_empty() {
                ("The code waits for Steam. Open it; your server stays on.", "الكود ينتظر Steam. افتحه، وسيرفرك يبقى يعمل.")
            } else if now.steam.code.is_empty() {
                ("Reaching Steam for your code…", "جارٍ أخذ كودك من Steam…")
            } else {
                ("The code is copied: paste it to your friends. A sun rises here for each one who joins.", "نُسخ الكود، فالصقه لأصدقائك. وكل من يدخل تشرق شمسه هنا.")
            }),
            (_, false) => (("Join your friend".to_owned(), "ادخل عند صديقك".to_owned()), if there > 1 {
                ("Press their sun and you are in. Everyone you join once stays here, as their code never changes.", "اضغط شمسه فتدخل عنده. كل من تدخل عنده مرة يبقى هنا، لأن كوده لا يتغيّر.")
            } else {
                ("With their code, once. After that their sun stays here, a press away.", "بكوده، مرة واحدة. بعدها تبقى شمسه هنا، وتدخل عنده بضغطة.")
            }),
            _ if now.lobby.answered => ((format!("{}'s server", now.lobby.host), format!("سيرفر {}", now.lobby.host)), ("You are in the lobby. Start playing when you like.", "أنت في غرفة الانتظار. ابدأ اللعب متى شئت.")),
            _ => (("Connecting…".to_owned(), "جارٍ الاتصال…".to_owned()), ("Your friend's server must be on, and their Steam open.", "يجب أن يكون سيرفر صديقك يعمل، وSteam مفتوحًا عنده.")),
        };
        let caption = rect.shrink2(vec2(18.0, 0.0));
        let at = |down: f32| Rect::from_x_y_ranges(caption.x_range(), rect.top() + down - 12.0..=rect.top() + down + 12.0);
        let first_line = at(if small { 22.0 } else { 27.0 });
        let ready = now.hosting || now.lobby.answered && now.lobby.error.is_empty();
        if lit && ready {
            ui.painter().circle_filled(part(l, first_line, 4.5, 4.5).center(), 4.5, READY_GREEN);
        }
        put(ui, l, part(l, first_line, if lit && ready { 18.0 } else { 0.0 }, caption.width() - 80.0), tr(l, &head.0, &head.1), strong(18.0), TEXT);
        if lit && now.lobby.max > 0 {
            far(ui, l, first_line, tr(l, &format!("{there} of {}", now.lobby.max), &format!("{there} من {}", now.lobby.max)), strong(14.5), TEXT, 76.0);
        }
        if !small {
            put(ui, l, at(50.0), tr(l, line.0, line.1), plain(13.0), Color32::from_rgb(227, 217, 236));
        }
        if self.net.tab == 0 && !lit {
            let rest = part(l, row, each, row.width());
            fitted(ui.painter(), pos2(rest.center().x, horizon + 34.0), Align2::CENTER_CENTER, tr(l, "7 places for your friends", "7 أماكن لأصدقائك"), plain(13.0), PALE, rest.width());
        }
    }

    /// The two cards under the horizon, `side` 0 on the reading side, in lines of one height.
    fn panel(&mut self, ui: &mut egui::Ui, l: &str, now: &Now, side: usize, tall: f32, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let pad = ("Controller not working? Turn off Steam Input and reopen Sunline.", "يد التحكم لا تعمل؟ أطفئ Steam Input، ثم أعد فتح Sunline.");
        let save = (Icon::Save, "Your online save", "حفظك في الأونلاين", ("Your story save is never changed", "حفظ قصتك لا يتغيّر"));
        match (self.net.tab, now.hosting || now.joined, side) {
            (0, false, 0) => {
                head(ui, l, tall, false, Icon::Flag, "How you play", "طريقة اللعب", ("", ""));
                let story = self.s.online_story;
                if let Some(v) = self.choice(ui, l, tall, "mode", ("Mode", "النوع"), &MODES, if story { "story" } else { "free" }, story) {
                    self.s.online_story = v == "story";
                }
                let mut police = self.s.online_police || story;
                self.flip(ui, l, tall, "police", ("Police", "الشرطة"), if story { ("always on with the story", "تعمل دائمًا مع القصة") } else { ("", "") }, !story, &mut police);
                if !story {
                    self.s.online_police = police;
                }
                let pvp = self.s.online_pvp;
                if let Some(v) = self.choice(ui, l, tall, "pvp", ("Fighting", "القتال"), &FIGHTS, if pvp { "all" } else { "ask" }, pvp) {
                    self.s.online_pvp = v == "all";
                }
                let map = self.s.online_map;
                if let Some(v) = self.choice(ui, l, tall, "map", ("Map", "الخريطة"), &MAPS, if map { "open" } else { "own" }, map) {
                    self.s.online_map = v == "open";
                }
                head(ui, l, tall, true, Icon::Key, "Who can join", "الدخول", ("", ""));
                let place = self.named(ui, l, tall, "password", ("Password", "كلمة السر"), ("", ""));
                secret(ui, l, "online password", place, &mut self.s.online_password, ("No password", "بلا كلمة سر"));
            }
            (0, false, _) => {
                head(ui, l, tall, false, Icon::People, "People and cars", "الناس والسيارات", ("", ""));
                for (key, name) in [("people", ("People", "الناس")), ("cars", ("Cars", "السيارات"))] {
                    let n = if key == "people" { self.s.online_people } else { self.s.online_traffic };
                    if let Some(v) = self.choice(ui, l, tall, key, name, &AMOUNTS, &n.to_string(), n != 50) {
                        let n = v.parse().unwrap_or(50);
                        if key == "people" { self.s.online_people = n } else { self.s.online_traffic = n }
                    }
                }
                let mut shared = self.s.online_shared;
                self.flip(ui, l, tall, "shared", ("The same for everyone", "مشتركة بين الجميع"), ("", ""), self.s.online_people + self.s.online_traffic > 0, &mut shared);
                self.s.online_shared = shared;
                head(ui, l, tall, true, save.0, save.1, save.2, save.3);
                self.save_row(ui, l, tall);
                caps(ui, l, tall, !self.s.online_story);
            }
            (0, true, 0) => {
                head(ui, l, tall, false, Icon::Send, "The code", "كود الدخول", ("It never changes: send it once", "ثابت، فأرسله مرة واحدة"));
                if !now.steam.error.is_empty() {
                    note(ui, l, ("Steam is closed or signed out, so there is no code yet.", "Steam مغلق أو لم تسجّل الدخول فيه، فلا كود الآن."), WARNING);
                    let line = plain_line(ui, l, tall, tr(l, "Once Steam is open", "بعد فتح Steam"), String::new());
                    if action(ui, l, line, tr(l, "Try again", "أعد المحاولة")) {
                        self.net.steam = Some(steamnet::host(online::PORT, ctx));
                    }
                } else {
                    let copied = self.net.copied == now.steam.code;
                    let button = (!now.steam.code.is_empty()).then(|| if copied { (tr(l, "Copied ✓", "نُسخ ✓"), Color32::from_rgb(37, 64, 54), Color32::from_rgb(155, 232, 186)) } else { (tr(l, "Copy", "نسخ"), SUNSET_ACTION, SUNSET_BG) });
                    let waits = button.is_none();
                    let (place, pressed) = code_box(ui, l, Stroke::new(1.0_f32, Color32::from_rgb(134, 76, 96)), button);
                    if waits {
                        put(ui, l, place, tr(l, "Reaching Steam…", "جارٍ الاتصال بـSteam…"), plain(14.5), QUIET);
                    } else {
                        put(ui, l, place, now.steam.code.clone(), strong(22.0), SUN);
                    }
                    if pressed {
                        self.copy(ctx, &now.steam.code);
                    }
                }
                match &now.router {
                    online::Router::Open(ip) => {
                        let address = format!("{ip}:{}", online::PORT);
                        let line = plain_line(ui, l, tall, tr(l, "Without Steam", "بدون Steam"), address.clone());
                        if action(ui, l, line, if self.net.copied == address { tr(l, "Copied ✓", "نُسخ ✓") } else { tr(l, "Copy", "نسخ") }) {
                            self.copy(ctx, &address);
                        }
                    }
                    online::Router::Asking => {
                        plain_line(ui, l, tall, tr(l, "Without Steam", "بدون Steam"), tr(l, "asking the router…", "جارٍ سؤال الراوتر…"));
                    }
                    // Nothing is said when the router does not open the port: the Steam code works without it.
                    _ => {}
                }
                head(ui, l, tall, true, Icon::People, "At your friend's", "عند صديقك", ("", ""));
                step(ui, l, 1, ("Opens Steam, and the same Sunline version.", "يفتح Steam، وSunline بنفس إصدارك."));
                step(ui, l, 2, ("Online → Join, and pastes the code.", "الأونلاين ← انضمام، ويلصق الكود."));
                note(ui, l, pad, QUIET);
            }
            (0, true, _) => {
                head(ui, l, tall, false, Icon::Flag, "Your server", "سيرفرك", ("Stop hosting to change these", "لتغييرها أوقف الاستضافة"));
                rules(ui, l, tall, &self.online_rules(), true);
                let password = self.s.online_password.clone();
                rule(ui, l, tall, tr(l, "Password", "كلمة السر"), if password.is_empty() { tr(l, "None", "بلا كلمة سر") } else { password });
                caps(ui, l, tall, !self.s.online_story);
            }
            (_, false, 0) => {
                head(ui, l, tall, false, Icon::Key, "Your friend's code", "كود صديقك", ("", ""));
                self.code_entry(ui, l, now, ctx);
                let place = self.named(ui, l, tall, "", ("Password", "كلمة السر"), ("", ""));
                if secret(ui, l, "online join password", place, &mut self.s.online_join_password, ("Only if it has one", "إن كانت له كلمة سر")) {
                    self.net.note = None;
                }
                head(ui, l, tall, true, save.0, save.1, save.2, save.3);
                self.save_row(ui, l, tall);
            }
            (_, false, _) => {
                head(ui, l, tall, false, Icon::Send, "First time with a friend?", "أول مرة مع صديق؟", ("", ""));
                step(ui, l, 1, ("They open Steam and start hosting in Sunline.", "يفتح صديقك Steam، ويبدأ الاستضافة من Sunline."));
                step(ui, l, 2, ("They send you their code, copied by itself.", "يرسل لك كوده، وقد نُسخ عنده وحده."));
                step(ui, l, 3, ("Paste it here once; then their sun is above.", "تلصقه هنا مرة واحدة، ثم تجد شمسه فوق."));
                note(ui, l, pad, QUIET);
                caps(ui, l, tall, true);
            }
            (_, true, 0) => {
                head(ui, l, tall, false, Icon::Flag, "The server's rules", "قوانين السيرفر", ("", ""));
                if now.lobby.answered {
                    rules(ui, l, tall, &now.lobby.rules, now.lobby.counted);
                } else {
                    plain_line(ui, l, tall, tr(l, "Connecting…", "جارٍ الاتصال…"), String::new());
                    ctx.request_repaint_after(std::time::Duration::from_secs(1));
                }
            }
            (_, true, _) => {
                head(ui, l, tall, false, save.0, save.1, save.2, save.3);
                self.save_row(ui, l, tall);
                head(ui, l, tall, true, Icon::People, "In the game", "داخل اللعبة", ("", ""));
                caps(ui, l, tall, !now.lobby.rules.story);
                note(ui, l, pad, QUIET);
            }
        }
    }

    /// A line with an option's name; the place for its control on the far side.
    fn named(&mut self, ui: &mut egui::Ui, l: &str, tall: f32, key: &'static str, name: (&str, &str), hint: (&str, &str)) -> Rect {
        let line = plain_line(ui, l, tall, tr(l, name.0, name.1), tr(l, hint.0, hint.1));
        if ui.rect_contains_pointer(line) {
            self.net.pointed = key;
        }
        let wide = if line.width() > 480.0 { 290.0 } else { 248.0 };
        part(l, line, line.width() - wide, line.width())
    }

    #[allow(clippy::too_many_arguments)]
    fn choice(&mut self, ui: &mut egui::Ui, l: &str, tall: f32, key: &'static str, name: (&str, &str), values: &[Choice], now: &str, lit: bool) -> Option<&'static str> {
        let place = self.named(ui, l, tall, key, name, ("", ""));
        control(&mut ui.new_child(egui::UiBuilder::new().max_rect(place)), l, key, values, now, lit)
    }

    #[allow(clippy::too_many_arguments)]
    fn flip(&mut self, ui: &mut egui::Ui, l: &str, tall: f32, key: &'static str, name: (&str, &str), hint: (&str, &str), works: bool, on: &mut bool) {
        ui.scope(|ui| {
            if !works {
                ui.disable();
            }
            let place = self.named(ui, l, tall, key, name, hint);
            let place = Rect::from_center_size(part(l, place, place.width() - 44.0, place.width()).center(), vec2(44.0, 24.0));
            let response = ui.interact(place, Id::new((key, "switch")), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                *on = !*on;
            }
            switch(ui, &response, *on);
        });
    }

    /// The friend's code, or their server's address: pasted or typed, and what it is under it.
    fn code_entry(&mut self, ui: &mut egui::Ui, l: &str, now: &Now, ctx: &egui::Context) {
        let id = Id::new("online code");
        let to = self.s.online_join.trim().to_owned();
        let whole = steamnet::parse_code(&to).is_some();
        let focus = ui.memory(|m| m.has_focus(id));
        let edge = Stroke::new(if focus { 1.6_f32 } else { 1.0 }, if whole { Color32::from_rgb(79, 143, 108) } else if focus { SUNSET_ACTION } else { LINE });
        let button = if to.is_empty() { (tr(l, "Paste", "لصق"), SUNSET_ACTION, SUNSET_BG) } else { (tr(l, "Clear", "مسح"), Color32::from_rgb(44, 32, 64), TEXT) };
        let (place, pressed) = code_box(ui, l, edge, Some(button));
        let typed = entry(ui, l, id, place, &mut self.s.online_join, "76561198…".to_owned(), strong(22.0), SUN);
        if typed.changed() {
            // Arabic digits as they are typed on an Arabic keyboard.
            self.s.online_join = self.s.online_join.chars().map(|c| match c { '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8), c => c }).collect();
            self.net.note = None;
        }
        if pressed {
            typed.request_focus();
            if to.is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            self.s.online_join.clear();
        }
        if typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && self.online_step(now).1.is_none() {
            self.online_join(ctx);
        }
        let (text, color) = if whole {
            (("The code is right ✓", "كود صحيح ✓"), READY_GREEN)
        } else if half_code(&to) {
            (("A Steam code has 17 digits and starts with 7656119.", "كود Steam من 17 رقمًا، ويبدأ بـ7656119."), WARNING)
        } else {
            (("Or the server's address, like 1.2.3.4:7788", "أو عنوان السيرفر، مثل 1.2.3.4:7788"), QUIET)
        };
        note(ui, l, text, color);
    }

    /// What is played on online: a new copy of the story each time, or a named save; and a new one from the story.
    fn save_row(&mut self, ui: &mut egui::Ui, l: &str, tall: f32) {
        let data = f10::data_dir();
        let place = self.named(ui, l, tall, "save", ("You play on", "تلعب على"), ("", ""));
        if let Some(name) = &mut self.net.new_save {
            let id = Id::new("online new save");
            let rect = Rect::from_center_size(place.center(), vec2(place.width(), 30.0));
            ui.painter().rect(rect, 10.0, WELL, box_edge(ui, id, rect, LINE));
            let button = part(l, rect, rect.width() - 62.0, rect.width()).shrink(3.0);
            let typed = entry(ui, l, id, part(l, rect, 12.0, rect.width() - 66.0), name, tr(l, "Its name, in English", "اسمه بالإنجليزية"), plain(14.5), TEXT);
            let whole = !online::name_chars(name).trim().is_empty();
            let add = press(ui, button, egui::Button::new(bold(if whole { tr(l, "Add", "إضافة") } else { tr(l, "Back", "رجوع") }, 13.0)).rounding(7.0));
            if whole && (add || typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                match online::saves_new(&data, name) {
                    Ok(n) => {
                        self.s.online_save = n;
                        self.net.new_save = None;
                        self.net.note = None;
                    }
                    Err(e) => self.net.note = Some((tr(l, "The save was not made", "لم يُصنع الحفظ"), online_error(l, &e))),
                }
            } else if add || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.net.new_save = None;
            }
            return;
        }
        let saves = online::saves_list(&data);
        let mut names = vec![tr(l, "A copy of my story", "نسخة من قصتي كل مرة")];
        names.extend(saves.iter().cloned());
        names.push(tr(l, "+ New, from my story", "+ حفظ جديد من قصتي"));
        // (A named save that is gone is played as a copy of the story.)
        let at = saves.iter().position(|n| *n == self.s.online_save).map_or(0, |i| i + 1);
        let rect = Rect::from_center_size(place.center(), vec2(place.width(), 30.0));
        match list(ui, l, "online save", rect, &names, Some(at), at > 0) {
            Some(0) => self.s.online_save.clear(),
            Some(i) if i > saves.len() => {
                self.net.new_save = Some(String::new());
                ui.memory_mut(|m| m.request_focus(Id::new("online new save")));
            }
            Some(i) => self.s.online_save = saves[i - 1].clone(),
            None => {}
        }
        // A named one can be taken away: it goes into Sunline's old files.
        if at > 0 {
            let line = Rect::from_x_y_ranges(ui.max_rect().x_range(), place.y_range());
            let from = width(ui, &tr(l, "You play on", "تلعب على"), plain(14.5)) + 12.0;
            let name = tr(l, "Remove", "إزالة");
            let place = part(l, line, from, from + width(ui, &name, plain(13.0)) + 4.0);
            let response = ui.interact(place, Id::new("online save gone"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr(l, "It goes into Sunline's old files", "ينتقل إلى مجلد old files في Sunline"));
            put(ui, l, place, name, plain(13.0), if response.hovered() { TEXT } else { SUNSET_PEACH });
            if response.clicked() {
                match online::saves_remove(&data, &saves[at - 1]) {
                    Ok(()) => self.s.online_save.clear(),
                    Err(e) => self.net.note = Some((tr(l, "The save was not removed", "لم يُزل الحفظ"), online_error(l, &e))),
                }
            }
        }
    }

    fn picked_server(&self) -> Option<online::Public> {
        let online::PublicList::Done(all) = &*self.net.public.lock().unwrap() else { return None };
        all.iter().find(|s| s.addr == self.net.pick).cloned()
    }

    /// The public servers: those that take this version first, the busiest on top, and the chosen one beside the list.
    fn public_servers(&mut self, ui: &mut egui::Ui, l: &str, bottom: f32, ctx: &egui::Context) {
        let all = match &*self.net.public.lock().unwrap() {
            online::PublicList::Done(all) => Ok(all.clone()),
            online::PublicList::Failed(e) => Err(Some(e.clone())),
            online::PublicList::Loading => Err(None),
            online::PublicList::Idle => Err(Some(String::new())),
        };
        if all == Err(Some(String::new())) {
            online::public_fetch(&self.net.public, ctx);
        }
        let small = ui.available_width() < 760.0;
        let servers = all.as_deref().unwrap_or_default();
        let find = self.net.find.trim().to_lowercase();
        let fits = |sv: &online::Public, filter: usize| match filter { 0 => sv.takes_us(), 1 => sv.takes_us() && sv.players > 0, _ => true };
        let shown: Vec<&online::Public> = servers.iter().filter(|s| if find.is_empty() { fits(s, self.net.filter) } else { s.name.to_lowercase().contains(&find) }).collect();
        if !shown.iter().any(|s| s.addr == self.net.pick) {
            self.net.pick = shown.first().map(|s| s.addr.clone()).unwrap_or_default();
            self.net.password.clear();
            if !shown.is_empty() {
                ctx.request_repaint();
            }
        }

        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.bottom(), Stroke::new(1.0_f32, EDGE));
        let mut x = 0.0;
        for (i, (en, ar)) in [("You can join", "تقدر تدخلها"), ("With players", "فيها لاعبون"), ("All servers", "كل السيرفرات")].into_iter().enumerate() {
            let on = find.is_empty() && self.net.filter == i;
            let (name, count) = (tr(l, en, ar), servers.iter().filter(|s| fits(s, i)).count().to_string());
            let (a, b) = (width(ui, &name, strong(14.5)), width(ui, &count, strong(13.0)));
            let cell = part(l, line, x, x + a + 8.0 + b);
            let response = ui.interact(cell.expand2(vec2(6.0, 0.0)), Id::new(("servers", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            put(ui, l, part(l, cell, 0.0, a + 1.0), name, if on { strong(14.5) } else { plain(14.5) }, if on || (response.hovered() && ui.is_enabled()) { TEXT } else { Color32::from_rgb(179, 167, 194) });
            put(ui, l, part(l, cell, a + 8.0, cell.width() + 1.0), count, if on { strong(13.0) } else { plain(13.0) }, if on { SUN } else { QUIET });
            if on {
                sunline(ui, l, Rect::from_x_y_ranges(cell.x_range(), line.bottom() - 1.0..=line.bottom() + 2.0));
            }
            if response.clicked() {
                self.net.filter = i;
                self.net.find.clear();
            }
            x += a + b + if small { 25.0 } else { 34.0 };
        }
        let refresh = Rect::from_center_size(part(l, line, line.width() - 15.0, line.width() - 15.0).center(), vec2(30.0, 30.0));
        let response = ui.interact(refresh, Id::new("servers again"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr(l, "Refresh the list", "تحديث القائمة"));
        ui.painter().rect_filled(refresh, 8.0, if response.hovered() { Color32::from_rgb(62, 46, 86) } else { Color32::from_rgb(44, 32, 64) });
        draw_icon(ui.painter(), refresh.center(), Icon::Refresh, SUNSET_PEACH);
        if response.clicked() {
            online::public_fetch(&self.net.public, ctx);
        }
        let playing: u64 = servers.iter().map(|s| s.players).sum();
        let (en, ar) = (format!("{playing} playing now"), format!("{} الآن", counted(playing, "لاعب واحد", "لاعبان", "لاعبين", "لاعبًا")));
        let rest = part(l, line, x, line.width() - 42.0);
        if !servers.is_empty() && rest.width() > 90.0 {
            far(ui, l, rest, tr(l, &en, &ar), plain(13.0), QUIET, rest.width());
        }

        ui.add_space(12.0);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), (bottom - ui.cursor().top() - 2.0).max(200.0)), Sense::hover());
        let beside = if small { 0.0 } else { 258.0 };
        let card = part(l, area, 0.0, area.width() - beside);
        ui.painter().rect_filled(card, 14.0, SUNSET_PANEL);
        if shown.is_empty() {
            let (text, color) = match &all {
                Err(None) => (("Reading the list…", "جارٍ قراءة القائمة…"), QUIET),
                Err(Some(e)) if !e.is_empty() => (("The list could not be read. Press refresh to try again.", "تعذّرت قراءة القائمة. اضغط التحديث للمحاولة من جديد."), WARNING),
                Err(_) => return,
                Ok(_) if !find.is_empty() => (("No server has that name.", "لا يوجد سيرفر بهذا الاسم."), QUIET),
                Ok(_) => (("No server here now. Try again in a little while.", "لا يوجد سيرفر هنا الآن. جرّب بعد قليل."), QUIET),
            };
            fitted(ui.painter(), pos2(card.center().x, card.top() + 40.0), Align2::CENTER_CENTER, tr(l, text.0, text.1), plain(14.5), color, card.width() - 32.0);
            return;
        }
        let mut join = false;
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(0.0, 6.0))).layout(egui::Layout::top_down(egui::Align::Min)));
        inside.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(("servers", self.net.filter, find.is_empty())).auto_shrink([false, false]).show_rows(&mut inside, 48.0, shown.len(), |ui, rows| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in rows {
                join |= self.server_row(ui, l, shown[i], i > 0, small);
            }
        });
        if beside > 0.0 {
            if let Some(sv) = self.picked_server() {
                self.server_card(ui, l, &sv, part(l, area, area.width() - beside + 10.0, area.width()));
            }
        }
        if join {
            let now = self.online_now();
            if self.online_step(&now).1.is_none() {
                self.online_go(&now, ctx);
            }
        }
    }

    /// One server: pressed it is chosen; pressed twice, joined.
    fn server_row(&mut self, ui: &mut egui::Ui, l: &str, sv: &online::Public, rule: bool, small: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let picked = self.net.pick == sv.addr;
        let (opens, busy) = (sv.takes_us(), sv.players > 0);
        if picked || (response.hovered() && ui.is_enabled()) {
            ui.painter().rect_filled(rect.shrink2(vec2(6.0, 1.0)), 8.0, if picked { Color32::from_rgb(61, 37, 73) } else { POINTED });
        }
        if rule {
            ui.painter().hline(rect.shrink2(vec2(16.0, 0.0)).x_range(), rect.top(), Stroke::new(1.0_f32, Color32::from_rgb(42, 31, 58)));
        }
        if response.clicked() && !picked {
            self.net.pick = sv.addr.clone();
            self.net.password.clear();
            self.net.note = None;
        }
        let line = rect.shrink2(vec2(16.0, 0.0));
        // A small sky: the more players, the higher its sun.
        let tile = Rect::from_center_size(part(l, line, 15.0, 15.0).center(), vec2(30.0, 30.0));
        let lit = busy && opens;
        let sky = shade(ui.ctx(), if lit { "tile lit" } else { "tile" }, [2, 60], |_, v| match (lit, v < 0.7) { (true, true) => Color32::from_rgb(74, 35, 88).lerp_to_gamma(Color32::from_rgb(201, 82, 124), v / 0.7), (true, false) => Color32::from_rgb(90, 40, 80), (false, true) => Color32::from_rgb(42, 29, 60), _ => Color32::from_rgb(53, 38, 74) });
        egui::Image::new((sky.id(), tile.size())).rounding(8.0).paint_at(ui, tile);
        if busy {
            sun(ui, Rect::from_min_max(tile.min, pos2(tile.right(), tile.top() + 21.0)), pos2(tile.center().x, tile.top() + 22.0 - 9.0 * filled(sv)), 8.0, opens, false);
        }
        // How many are in it, in one column.
        let numbers = part(l, line, line.width() - 62.0, line.width());
        let color = if !opens { Color32::from_rgb(143, 131, 160) } else if busy { SUN } else { QUIET };
        ui.painter().text(pos2(numbers.left() + 26.0, numbers.center().y), Align2::RIGHT_CENTER, sv.players.to_string(), strong(14.5), color);
        ui.painter().text(pos2(numbers.left() + 26.0, numbers.center().y), Align2::LEFT_CENTER, format!("/{}", sv.max), plain(13.0), QUIET);
        let mut end = line.width() - 74.0;
        if sv.locked && opens && picked && small {
            // (No card beside the list there: its password is written in its own line.)
            let place = part(l, line, end - 130.0, end);
            secret(ui, l, "server password", place, &mut self.net.password, ("Password", "كلمة السر"));
            end -= 140.0;
        } else if sv.locked {
            draw_icon(ui.painter(), part(l, line, end - 8.0, end - 8.0).center(), Icon::Lock, if opens { SUNSET_PEACH } else { QUIET });
            end -= 28.0;
        }
        for (there, (en, ar), color) in [(!opens, ("newer version", "إصدار أحدث"), WARNING), (sv.official, ("Official", "رسمي"), READY_GREEN)] {
            if there {
                let text = tr(l, en, ar);
                let wide = width(ui, &text, plain(13.0));
                put(ui, l, part(l, line, end - wide - 1.0, end), text, plain(13.0), color);
                end -= wide + 12.0;
            }
        }
        let color = if !opens { Color32::from_rgb(143, 131, 160) } else if busy || picked { TEXT } else { Color32::from_rgb(205, 195, 217) };
        let place = part(l, line, 42.0, end);
        let name = server_name(ui, l, &sv.name, if picked { strong(14.5) } else { plain(14.5) }, color, place.width(), 1);
        let at = if l == "ar" { place.right() } else { place.left() };
        ui.painter().with_clip_rect(place.intersect(ui.clip_rect())).galley(pos2(at, place.center().y - name.size().y / 2.0), name, color);
        response.double_clicked()
    }

    /// The chosen server beside the list.
    fn server_card(&mut self, ui: &mut egui::Ui, l: &str, sv: &online::Public, rect: Rect) {
        ui.painter().rect_filled(rect, 14.0, SUNSET_PANEL);
        let band = Rect::from_min_size(rect.min, vec2(rect.width(), 124.0));
        sky_band(ui, band, if sv.players > 0 { filled(sv) } else { 0.0 }, false);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.left() + 16.0, band.bottom() + 12.0), rect.max - vec2(16.0, 16.0))).layout(egui::Layout::top_down(text_align(l))));
        let ui = &mut inside;
        ui.spacing_mut().item_spacing.y = 0.0;
        let name = server_name(ui, l, &sv.name, strong(16.0), TEXT, ui.available_width(), 3);
        let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), name.size().y), Sense::hover());
        ui.painter().galley(if l == "ar" { space.right_top() } else { space.left_top() }, name, TEXT);
        ui.add_space(8.0);
        let opens = sv.takes_us();
        fact(ui, l, 34.0, tr(l, "Players", "اللاعبون"), tr(l, &format!("{} of {}", sv.players, sv.max), &format!("{} من {}", sv.players, sv.max)), TEXT);
        fact(ui, l, 34.0, tr(l, "Its version", "إصدار السيرفر"), if opens { format!("{} ✓", sv.version) } else { sv.version.clone() }, if opens { READY_GREEN } else { WARNING });
        fact(ui, l, 34.0, tr(l, "Password", "كلمة سر"), if sv.locked { tr(l, "Yes", "نعم") } else { tr(l, "No", "لا") }, TEXT);
        ui.add_space(8.0);
        if !opens {
            paragraph(ui, l, (&format!("Your online version is {}. This server is newer, so it does not let you in.", online::VERSION), &format!("إصدار الأونلاين عندك {}، وهذا السيرفر أحدث منه فلا يُدخلك.", online::VERSION)), plain(13.0), QUIET, 4);
        } else if sv.locked {
            paragraph(ui, l, ("The server's password", "كلمة سر السيرفر"), plain(13.0), QUIET, 1);
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            secret(ui, l, "server password", line, &mut self.net.password, ("Write it here", "اكتبها هنا"));
        } else if sv.players == 0 {
            paragraph(ui, l, ("Nobody is in it now.", "لا أحد فيه الآن."), plain(13.0), QUIET, 1);
        }
    }
}

/// The friends with this one first: joined again they are not there twice.
fn befriend(all: &mut Vec<Friend>, friend: Friend) {
    if friend.name.is_empty() || friend.code.is_empty() {
        return;
    }
    all.retain(|f| f.code != friend.code);
    all.insert(0, friend);
    all.truncate(FRIENDS);
}

/// Digits that are not a whole Steam code (an address has a dot or a letter).
fn half_code(text: &str) -> bool {
    !text.is_empty() && steamnet::parse_code(text).is_none() && text.chars().all(|c| c.is_ascii_digit() || c.is_whitespace())
}

/// Everyone in the server, and whether they play: the host first, or this player while nothing is known yet.
fn people(lobby: &online::LobbyView, me: &str) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = Vec::new();
    for name in lobby.lobby.iter().chain(&lobby.playing) {
        if !all.iter().any(|(n, _)| n == name) {
            all.push((name.clone(), lobby.playing.contains(name)));
        }
    }
    if !all.iter().any(|(n, _)| n == me) {
        all.push((me.to_owned(), false));
    }
    all.sort_by_key(|(n, _)| *n != lobby.host);
    all.truncate(8);
    all
}

/// How many are in this Sunline's server.
fn crowd(lobby: &online::LobbyView) -> (String, String) {
    let n = lobby.lobby.iter().chain(&lobby.playing).collect::<std::collections::BTreeSet<_>>().len() as u64;
    if n < 2 {
        return ("Nobody has joined yet".into(), "لم يدخل أحد بعد".into());
    }
    let ar = if n == 2 { "اثنان متصلان".to_owned() } else { format!("{n} متصلون") };
    match lobby.playing.len() as u64 {
        0 => (format!("{n} connected"), ar),
        k => (format!("{n} connected, {k} in the game"), format!("{ar}، و{} داخل اللعبة", counted(k, "واحد", "اثنان", "", "").trim_end())),
    }
}

/// A server's name on the reading side, in `most` lines at most: without the pictures no font here has, and with its end
/// left out where it is too long. (An Arabic one, already turned for drawing, is one line, cut by the painter.)
fn server_name(ui: &egui::Ui, l: &str, name: &str, font: egui::FontId, color: Color32, room: f32, most: usize) -> Arc<egui::Galley> {
    ui.fonts(|f| {
        let known: String = name.chars().filter(|c| f.has_glyph(&font, *c)).collect();
        let shown = typed_text(known.trim());
        let mut job = egui::text::LayoutJob::simple(shown.clone(), font, color, if shown == known.trim() { room } else { f32::INFINITY });
        (job.wrap.max_rows, job.wrap.break_anywhere) = (most, most == 1);
        job.halign = text_align(l);
        f.layout_job(job)
    })
}

/// How full a server is, for its sun: a third is a high one already.
fn filled(sv: &online::Public) -> f32 {
    (sv.players as f32 / sv.max.max(1) as f32 * 2.2).min(1.0)
}

/// The day of the last time, short: today, yesterday, so many days or weeks ago.
fn days(l: &str, last: u64) -> String {
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(last);
    let day = |t: std::time::SystemTime| saves::stamp(t).get(..10).map(str::to_owned);
    let now = std::time::SystemTime::now();
    let n = now.duration_since(at).unwrap_or_default().as_secs() / 86_400;
    if day(at) == day(now) {
        tr(l, "today", "اليوم")
    } else if day(at) == day(now - std::time::Duration::from_secs(86_400)) {
        tr(l, "yesterday", "أمس")
    } else if n < 7 {
        tr(l, &format!("{} days ago", n.max(2)), &format!("قبل {}", counted(n.max(2), "", "يومين", "أيام", "")))
    } else {
        let n = n / 7;
        tr(l, &if n == 1 { "a week ago".to_owned() } else { format!("{n} weeks ago") }, &format!("قبل {}", counted(n, "أسبوع", "أسبوعين", "أسابيع", "أسبوعًا")))
    }
}

/// The letter in a player's sun.
fn first(name: &str) -> String {
    name.trim().chars().next().map_or("?".into(), |c| c.to_uppercase().to_string())
}

fn mode(r: &online::Rules) -> (&'static str, &'static str) {
    if r.story { ("Story missions", "مهام القصة") } else if r.police { ("Free roam with police", "تجول حر مع الشرطة") } else { ("Free roam, no police", "تجول حر بلا شرطة") }
}

fn fights(r: &online::Rules) -> (&'static str, &'static str) {
    if r.pvp { ("Open to all", "مفتوح للجميع") } else { ("Those who type /pvp", "لمن يكتب \u{200E}/pvp") }
}

/// The people and cars of a server; `counted`: how many is known.
fn world(r: &online::Rules, counted: bool) -> (String, String) {
    if r.people + r.traffic == 0 {
        return ("Players only".into(), "لاعبون فقط".into());
    }
    if !counted {
        return ("Yes".into(), "نعم".into());
    }
    let of = |n: u8| AMOUNTS.iter().find(|a| a.0 == n.to_string()).map_or((format!("{n}%"), format!("{n}%")), |a| (a.1.to_owned(), a.2.to_owned()));
    let (a, b) = (of(r.people), of(r.traffic));
    if r.people == r.traffic { a } else { (format!("{} / {}", a.0, b.0), format!("{} / {}", a.1, b.1)) }
}

/// What a server plays, a line each.
fn rules(ui: &mut egui::Ui, l: &str, tall: f32, r: &online::Rules, counted: bool) {
    let (mut en, mut ar) = world(r, counted);
    if r.people + r.traffic > 0 {
        en += if r.shared { " · the same for all" } else { " · each their own" };
        ar += if r.shared { " · نفسها للجميع" } else { " · لكل لاعب وحده" };
    }
    let map = if r.map { ("All open", "مكشوفة كاملة") } else { ("As each save has it", "كحفظ كل لاعب") };
    for (name, value) in [(("Mode", "النوع"), mode(r)), (("People and cars", "الناس والسيارات"), (en.as_str(), ar.as_str())), (("Fighting", "القتال"), fights(r)), (("Map", "الخريطة"), map)] {
        rule(ui, l, tall, tr(l, name.0, name.1), tr(l, value.0, value.1));
    }
}

fn rule(ui: &mut egui::Ui, l: &str, tall: f32, name: String, value: String) {
    let end = width(ui, &name, plain(14.5));
    let line = plain_line(ui, l, tall, name, String::new());
    far(ui, l, line, value, plain(14.5), TEXT, line.width() - end - 12.0);
}

/// A line with a name, and something quieter after it.
fn plain_line(ui: &mut egui::Ui, l: &str, tall: f32, name: String, hint: String) -> Rect {
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    let end = put(ui, l, line, name, plain(14.5), TEXT);
    if !hint.is_empty() {
        put(ui, l, part(l, line, end + 8.0, line.width() - 60.0), joined(l, vec![String::new(), hint]).trim().to_owned(), plain(13.0), QUIET);
    }
    line
}

/// A group's title: its icon, and on the far side a quiet word about it. `rule`: a line over it, across the card.
#[allow(clippy::too_many_arguments)]
fn head(ui: &mut egui::Ui, l: &str, tall: f32, rule: bool, icon: Icon, en: &str, ar: &str, aside: (&str, &str)) {
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    if rule {
        ui.painter().hline(line.expand2(vec2(16.0, 0.0)).x_range(), line.top(), Stroke::new(1.0_f32, EDGE));
    }
    draw_icon(ui.painter(), part(l, line, 10.0, 10.0).center(), icon, HEAD);
    let end = put(ui, l, part(l, line, 28.0, line.width()), tr(l, en, ar), strong(14.5), HEAD) + 28.0;
    if !aside.0.is_empty() {
        far(ui, l, line, tr(l, aside.0, aside.1), plain(13.0), QUIET, line.width() - end - 12.0);
    }
}

fn note(ui: &mut egui::Ui, l: &str, text: (&str, &str), color: Color32) {
    ui.add_space(6.0);
    ui.with_layout(egui::Layout::top_down(text_align(l)), |ui| paragraph(ui, l, text, plain(13.0), color, 2));
    ui.add_space(4.0);
}

fn step(ui: &mut egui::Ui, l: &str, n: u8, text: (&str, &str)) {
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let disc = part(l, line, 13.0, 13.0).center();
    ui.painter().circle_filled(disc, 13.0, Color32::from_rgb(53, 38, 74));
    ui.painter().text(disc, Align2::CENTER_CENTER, n.to_string(), strong(14.5), SUNSET_PEACH);
    put(ui, l, part(l, line, 38.0, line.width()), tr(l, text.0, text.1), plain(14.5), TEXT);
}

/// The game's keys online, under a line of their own.
fn caps(ui: &mut egui::Ui, l: &str, tall: f32, free: bool) {
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::hover());
    ui.painter().hline(line.expand2(vec2(16.0, 0.0)).x_range(), line.top(), Stroke::new(1.0_f32, EDGE));
    let mut keys = vec![("Enter", "Chat", "الدردشة"), ("F3", "Players", "اللاعبون"), ("M", "Map", "الخريطة"), ("F2", "Menu", "القائمة")];
    keys.retain(|k| free || k.0 != "M");
    key_caps(ui, l, line, &keys);
}

/// A button at the far end of a line.
fn action(ui: &mut egui::Ui, l: &str, line: Rect, name: String) -> bool {
    let wide = width(ui, &name, strong(14.5)) + 28.0;
    let place = Rect::from_center_size(part(l, line, line.width() - wide, line.width()).center(), vec2(wide, 30.0));
    press(ui, place, egui::Button::new(bold(name, 14.5)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0_f32, Color32::from_rgb(112, 92, 134))).rounding(10.0))
}

/// A button exactly over `place`, what follows it left where it was. Whether it was pressed.
fn press(ui: &mut egui::Ui, place: Rect, button: egui::Button) -> bool {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
    child.spacing_mut().button_padding.y = 2.0;
    child.put(place, button).clicked()
}

/// The large box of a code, with its button (its name, its colour and its letters'). The place for the code, and whether
/// the button was pressed.
fn code_box(ui: &mut egui::Ui, l: &str, edge: Stroke, button: Option<(String, Color32, Color32)>) -> (Rect, bool) {
    let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
    let rect = Rect::from_min_max(space.min + vec2(0.0, 2.0), space.max - vec2(0.0, 4.0));
    ui.painter().rect(rect, 12.0, WELL, edge);
    let mut end = 16.0;
    let pressed = button.is_some_and(|(name, fill, color)| {
        end = 107.0;
        press(ui, part(l, rect, rect.width() - 95.0, rect.width() - 7.0).shrink2(vec2(0.0, 7.0)), egui::Button::new(bold(name, 15.0).color(color)).fill(fill).rounding(9.0))
    });
    (part(l, rect, 16.0, rect.width() - end), pressed)
}

/// A password's box in the middle of `place`'s height. Whether it was typed in.
fn secret(ui: &mut egui::Ui, l: &str, id: &'static str, place: Rect, text: &mut String, hint: (&str, &str)) -> bool {
    let rect = Rect::from_center_size(place.center(), vec2(place.width(), 30.0));
    let id = Id::new(id);
    ui.painter().rect(rect, 10.0, WELL, box_edge(ui, id, rect, if text.is_empty() { EDGE } else { EMBER }));
    let mut now = text.clone();
    let typed = entry(ui, l, id, rect.shrink2(vec2(12.0, 0.0)), &mut now, tr(l, hint.0, hint.1), plain(14.5), TEXT).changed();
    if typed {
        *text = online::password_chars(&now);
    }
    typed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Joined again, a friend moves to the front with what is known now; the oldest goes when there is no more room.
    #[test]
    fn friends_are_kept_once_newest_first() {
        let of = |n: usize, name: &str| Friend { code: n.to_string(), name: name.into(), last: n as u64, ..Default::default() };
        let mut all = Vec::new();
        for n in 0..9 {
            befriend(&mut all, of(n, "Khalid"));
        }
        befriend(&mut all, of(5, "Fahad"));
        befriend(&mut all, of(20, ""));
        assert_eq!(all.len(), FRIENDS);
        assert_eq!((all[0].code.as_str(), all[0].name.as_str(), all[1].code.as_str()), ("5", "Fahad", "8"));
        assert_eq!(all.iter().filter(|f| f.code == "5").count(), 1);
    }

    #[test]
    fn a_code_that_is_not_whole_is_no_address() {
        assert!(half_code("7656119") && half_code("76561198012345678 9"));
        assert!(!half_code("76561198012345678") && !half_code("1.2.3.4") && !half_code("") && !half_code("play.example.com"));
    }

    /// The host is first, everyone once, and this player is there before the server says so.
    #[test]
    fn everyone_has_one_sun() {
        let lobby = online::LobbyView { lobby: vec!["Fahad".into(), "Khalid".into()], playing: vec!["Khalid".into(), "Turki".into()], host: "Khalid".into(), ..Default::default() };
        let names: Vec<(String, bool)> = people(&lobby, "SAMY");
        assert_eq!(names.iter().map(|(n, p)| (n.as_str(), *p)).collect::<Vec<_>>(), [("Khalid", true), ("Fahad", false), ("Turki", true), ("SAMY", false)]);
        assert_eq!(people(&Default::default(), "SAMY"), [("SAMY".to_owned(), false)]);
        assert_eq!(crowd(&lobby).1, "3 متصلون، واثنان داخل اللعبة");
        assert_eq!(crowd(&Default::default()).0, "Nobody has joined yet");
    }

    #[test]
    fn a_servers_world_is_said_as_it_was_chosen() {
        let of = |people, traffic| world(&online::Rules { people, traffic, ..Default::default() }, true).0;
        assert_eq!([of(0, 0), of(50, 50), of(25, 100), of(60, 60)], ["Players only", "Half", "Few / Full", "60%"]);
    }
}
