//! The mod's menu: F5 (or RB + D-pad Right on an Xbox pad) opens and closes it. It is a small
//! window of its own laid over the game window (topmost, never focused, mouse passes through),
//! drawn with plain Windows drawing, so it is the same on every runtime and never touches the
//! game's picture. Every change applies at once and is written to protagonist-swap.ini.
//!
//! Since alpha 1.5 it has two screens. The main one has a card for each lead: who they play as
//! with that character's picture, and under it their outfit and the wardrobe switch; a third card
//! holds what is for both. "Plays as" is changed in the picker (Enter or A): a grid of every
//! character's picture, in groups (`grid`), with a search that is typed into. Left and Right on
//! "plays as" step through the lead and the main cast only. Keyboard, Xbox pad and the mouse wheel
//! (in the picker) drive it. The pictures come from the player's own files (`pics`).
//!
//! How it looks was settled on web mock-ups of these two screens, the first reworked with unslop by
//! Damir Sokolovsky (@heydamir, CC BY 4.0, https://github.com/heydamir/unslop): neutral greys, the
//! mod's pink only at the place chosen (a tick, or a ring around a picture), values at the right,
//! keys shown as keycaps, one plain line that says what the chosen row does.

use std::cell::Cell;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    CreateRoundRectRgn, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GdiFlush, GetTextExtentPoint32W, HBITMAP, HDC, HGDIOBJ,
    IntersectClipRect, InvalidateRect, PAINTSTRUCT, RestoreDC, SRCCOPY, SaveDC, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    TRANSPARENT, TextOutW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE, XInputGetState,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetClientRect,
    GetForegroundWindow, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, LWA_ALPHA, MSG, MSLLHOOKSTRUCT,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW, SW_HIDE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage,
    UnhookWindowsHookEx, WH_MOUSE_LL, WM_MOUSEWHEEL, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::grid::{self, Grid, Move};
use crate::pics;
use crate::settings::{self, Group, Wardrobe};

static OPEN: AtomicBool = AtomicBool::new(false);
/// The place in the main screen's items.
static ROW: AtomicUsize = AtomicUsize::new(0);
static OVERLAY: AtomicUsize = AtomicUsize::new(0);
/// The picker: 0 closed, 1 open for Lucia, 2 for Jason; the place among its characters, the column
/// Up and Down keep to, how far down the grid is moved; what has been typed into its search; what
/// the mouse wheel has turned since it was last read.
static PICK: AtomicUsize = AtomicUsize::new(0);
static PICK_AT: AtomicUsize = AtomicUsize::new(0);
static PICK_COLUMN: AtomicUsize = AtomicUsize::new(0);
static PICK_SCROLL: AtomicI32 = AtomicI32::new(0);
static QUERY: Mutex<String> = Mutex::new(String::new());
static WHEEL: AtomicI32 = AtomicI32::new(0);
/// Whether the menu was last driven with the pad: the key hints then name the pad's buttons.
static PAD: AtomicBool = AtomicBool::new(false);

pub fn is_open() -> bool {
    OPEN.load(Relaxed)
}

/// Whether the picker is open: every key, and the mouse wheel, is the menu's then.
pub fn picking() -> bool {
    OPEN.load(Relaxed) && PICK.load(Relaxed) != 0
}

/// Alpha 2.2: the "Menu key" row waits for the new key; every key is the menu's then.
static CAPTURE: AtomicBool = AtomicBool::new(false);

pub fn capturing() -> bool {
    OPEN.load(Relaxed) && CAPTURE.load(Relaxed)
}

// The colours: Sunline's: one purple ramp for the surfaces and the three kinds of text, peach
// as the only accent (a tick or a ring at the place chosen, the search's caret), amber for a caution.
const PAGE: u32 = rgb(0x14, 0x0E, 0x1D);
const CARD: u32 = rgb(0x1C, 0x14, 0x28);
const RAISED: u32 = rgb(0x2C, 0x1F, 0x3D);
/// The primary text at 8% over the page, and a raised surface's top edge.
const HAIR: u32 = rgb(0x2A, 0x1F, 0x3A);
const SHINE: u32 = rgb(0x43, 0x30, 0x5C);
/// The circle of who has no picture.
const DISC: u32 = rgb(0x3A, 0x2A, 0x4F);
const TEXT: u32 = rgb(0xF6, 0xF0, 0xFA);
const SECOND: u32 = rgb(0xB3, 0xA6, 0xC4);
const MUTED: u32 = rgb(0x94, 0x85, 0xAB);
const ACCENT: u32 = rgb(0xFF, 0x8E, 0x89);
const CAUTION: u32 = rgb(0xFF, 0xBE, 0x5A);

// The measures, from the mock-up. Those of the picker's grid are in `grid`.
const WIDTH: i32 = 400;
const HEAD_H: i32 = 48;
const EDGE: i32 = 20;
/// A card: 8 px from the window's edge, 4 px of padding, its rows 12 px further in.
const CARD_X: i32 = 8;
const CARD_W: i32 = WIDTH - 2 * CARD_X;
const ITEM_X: i32 = CARD_X + 4;
const ITEM_W: i32 = CARD_W - 8;
const ROLE_H: i32 = 76;
const ROW_H: i32 = 32;
/// Room for two lines of help, so that the window keeps its height from row to row.
const FOOT_H: i32 = 84;
const PICK_TOP: i32 = HEAD_H + 12 + 36 + 4;
/// The grid, then the panel of who is chosen (8 px, 64 px), then the keys.
const PICK_HEIGHT: i32 = PICK_TOP + grid::VIEW_H + 72 + 48;
/// The tallest the window may get. With both cards open it is 660, the picker 592.
const MOST_HEIGHT: i32 = 720;

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// What can be chosen on the main screen. A lead who is themselves has only "plays as".
#[derive(Clone, Copy, PartialEq)]
enum Item {
    Plays(usize),
    Outfit(usize),
    Wardrobe(usize),
    Moves(usize),
    Places,
    Mod,
    /// PRIVATE build: Vicki's own voice on Lucia's lines.
    Voice,
    MenuKey,
    /// The characters' own bodies, for both leads: very experimental, so last of all.
    OwnBody,
}

/// The items under a lead's "plays as": only the moves while the lead is themselves.
fn under(lead: usize) -> Vec<Item> {
    let key = settings::character(lead).key;
    if key == 0 {
        // Alpha 2.1: a lead as themselves can still fight like the other lead.
        return vec![Item::Moves(lead)];
    }
    let mut list = vec![Item::Outfit(lead), Item::Wardrobe(lead), Item::Moves(lead)];
    // PRIVATE build: the voice toggle lives in Lucia's card, and only while she plays as Vicki.
    if crate::VOICE_IN && lead == 0 && settings::character(0).id == "vicki" {
        list.push(Item::Voice);
    }
    list
}

fn items() -> Vec<Item> {
    let mut list = Vec::new();
    for lead in 0..settings::LEADS {
        list.push(Item::Plays(lead));
        list.extend(under(lead));
    }
    list.extend([Item::Places, Item::Mod, Item::MenuKey, Item::OwnBody]);
    list
}

/// Where everything of the main screen is: each item's place, each card's, and the height.
fn layout() -> (Vec<(Item, RECT)>, Vec<RECT>, i32) {
    let (mut places, mut cards) = (Vec::new(), Vec::new());
    let item = |y: i32, h: i32| RECT { left: ITEM_X, top: y, right: ITEM_X + ITEM_W, bottom: y + h };
    let mut y = HEAD_H + 8;
    let mut card = |rows: Vec<(Item, i32)>, y: &mut i32| {
        let top = *y;
        *y += 4;
        for (it, h) in rows {
            places.push((it, item(*y, h)));
            *y += h;
        }
        *y += 4;
        cards.push(RECT { left: CARD_X, top, right: CARD_X + CARD_W, bottom: *y });
        *y += 8;
    };
    for lead in 0..settings::LEADS {
        let mut rows = vec![(Item::Plays(lead), ROLE_H)];
        rows.extend(under(lead).into_iter().map(|it| (it, ROW_H)));
        card(rows, &mut y);
    }
    card(vec![(Item::Places, ROW_H), (Item::Mod, ROW_H), (Item::MenuKey, ROW_H), (Item::OwnBody, ROW_H)], &mut y);
    (places, cards, y + FOOT_H)
}

/// The window's height now: the main screen's, or the picker's.
fn height() -> i32 {
    if picking() { PICK_HEIGHT } else { layout().2.min(MOST_HEIGHT) }
}

fn lead_name(lead: usize) -> &'static str {
    ["Lucia", "Jason"][lead]
}

/// The first word of the name of the character a lead plays as ("Brian", "Donatello").
fn short_name(lead: usize) -> String {
    let c = settings::character(lead);
    c.name.split(' ').next().unwrap_or(c.name).chars().take(14).collect()
}

/// The name a card shows: the character's, or "Herself" / "Himself".
fn plays_text(lead: usize) -> &'static str {
    let c = settings::character(lead);
    if c.key == 0 { ["Herself", "Himself"][lead] } else { c.name }
}

/// What is to be said of the character a lead plays as, if anything: that it cannot be worn, or
/// that it is of the other kind (a man's look on Lucia's skeleton, a woman's on Jason's).
fn plays_note(lead: usize) -> &'static str {
    if settings::character(lead).key == 0 {
        return "";
    }
    match crate::wears::status(lead) {
        crate::wears::NO_LOOKS => CANNOT,
        crate::wears::NOT_FOUND => "Not in this game",
        _ if settings::other_kind(lead, settings::character_index(lead)) => "Experimental",
        _ => "",
    }
}

const CANNOT: &str = "Can't be worn: has no outfits";

/// The characters found to have no outfits since the game was started (model keys), for either
/// lead: the picker says so before they are chosen again.
static NO_OUTFITS: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Notes how it went with a character a lead was given (see `wears::status`).
fn tried(key: u64, status: usize) {
    let Ok(mut none) = NO_OUTFITS.lock() else { return };
    match status {
        crate::wears::NO_LOOKS if !none.contains(&key) => none.push(key),
        crate::wears::READY => none.retain(|k| *k != key),
        _ => {}
    }
}

/// What the picker says of the character at `who` of a lead's list, if anything.
fn note_on(lead: usize, who: usize) -> &'static str {
    let key = settings::roster(lead).get(who).map_or(0, |c| c.key);
    if who == settings::character_index(lead) {
        plays_note(lead)
    } else if NO_OUTFITS.lock().is_ok_and(|n| n.contains(&key)) {
        CANNOT
    } else if settings::other_kind(lead, who) {
        "Experimental"
    } else {
        ""
    }
}

/// How many outfits the menu offers for a lead's character (0: not known yet), the mod's own
/// one (Vicki's base skin) among them.
fn outfits(lead: usize) -> usize {
    match crate::wears::looks(lead) {
        0 => 0,
        n => n + crate::wears::extra_looks(lead),
    }
}

/// An item's name and what it is set to.
fn item_text(item: Item) -> (&'static str, String) {
    let on_off = |on: bool| if on { "On".to_string() } else { "Off".to_string() };
    match item {
        Item::Plays(lead) => (["Lucia plays as", "Jason plays as"][lead], plays_text(lead).to_string()),
        Item::Outfit(lead) => {
            let (n, own) = (outfits(lead), crate::wears::looks(lead));
            let look = if n == 0 { settings::look(lead) } else { settings::look(lead).min(n - 1) };
            ("Outfit", if n == 0 { look.to_string() } else if look >= own { "Base skin".into() } else { format!("{look} of {}", n - 1) })
        }
        Item::Wardrobe(lead) if settings::body_theirs(lead) => ("Wardrobe", "Not used".into()),
        Item::Wardrobe(lead) => ("Wardrobe", on_off(settings::wardrobe(lead) != Wardrobe::Off)),
        Item::Moves(lead) => (
            "Moves",
            match settings::moves(lead) {
                1 => format!("{}'s", lead_name(1 - lead)),
                2 => "Theirs".into(),
                _ => format!("{}'s", lead_name(lead)),
            },
        ),
        Item::Places => ("Swap places", on_off(settings::swap_places())),
        Item::Mod => ("Mod", on_off(!settings::restore())),
        Item::Voice => ("Vicki voice", on_off(settings::voice())),
        Item::MenuKey => ("Menu key", if CAPTURE.load(Relaxed) { "Press a key...".into() } else { settings::menu_key_name() }),
        Item::OwnBody => ("Own body", on_off(settings::own_body())),
    }
}

/// The one line under the cards: what the item chosen is, or does as it is set now.
fn item_help(item: Item) -> String {
    match item {
        Item::Plays(lead) => format!("Who {} looks like, everywhere in the game", lead_name(lead)),
        Item::Outfit(lead) => match outfits(lead) {
            0 => format!("One of {}'s own outfits", short_name(lead)),
            n => format!("One of {}'s own {n} outfits", short_name(lead)),
        },
        Item::Wardrobe(lead) => {
            if settings::body_theirs(lead) {
                "Not used while Own body is on (last row)".into()
            } else if settings::wardrobe(lead) == Wardrobe::Off {
                format!("{} stays in the outfit above", short_name(lead))
            } else {
                format!("Clothes from the game's wardrobe and shops go on {}", short_name(lead))
            }
        }
        Item::Moves(lead) => match settings::moves(lead) {
            1 => format!("Fights like {}; after a load", lead_name(1 - lead)),
            2 => format!("Fights as {} does in the game; after a load", short_name(lead)),
            _ => format!("Fights like {}; after a load", lead_name(lead)),
        },
        Item::Places => {
            if settings::swap_places() {
                "The game's own one appears as Lucia or Jason, so nobody is doubled".into()
            } else {
                "The game's own one stays as they are".into()
            }
        }
        Item::OwnBody => "Characters use their own skeleton: no wardrobe, partner scenes may break; after a load".into(),
        Item::Mod => if settings::restore() { "Lucia and Jason are as the game has them" } else { "On" }.into(),
        Item::Voice => voice_help(settings::voice(), settings::restore(), settings::character(0).id).into(),
        Item::MenuKey => {
            if CAPTURE.load(Relaxed) {
                if PAD.load(Relaxed) {
                    "Press the new key on the keyboard (B: keep the old one)".into()
                } else {
                    "Press the new key for this menu (Escape: keep the old one)".into()
                }
            } else {
                "The key that opens this menu; Enter to change it".into()
            }
        }
    }
}

/// PRIVATE build: the help line of the "Vicki voice" row.
fn voice_help(on: bool, mod_off: bool, lucia: &str) -> &'static str {
    if !on {
        "Lucia's lines in her own voice"
    } else if mod_off {
        "Only while the mod is on"
    } else if lucia != "vicki" {
        "Only while Lucia plays as Vicki"
    } else {
        "Vicki's voice on Lucia's lines; lines already heard after a load"
    }
}

/// Left (-1) or right (+1) on an item.
fn change(item: Item, step: i32) {
    match item {
        Item::Plays(lead) => {
            // The lead and the main cast only; from anyone else, to the lead.
            let n = settings::quick(lead) as i32;
            let at = settings::character_index(lead) as i32;
            let to = if at >= n { 0 } else { (at + step).rem_euclid(n) };
            settings::set_character(lead, to as usize);
            crate::log(&format!("menu: {} plays as {}", lead_name(lead), settings::character(lead).name));
        }
        Item::Outfit(lead) => {
            // The character's own number of looks once it is known, else as far as is looked.
            let n = match outfits(lead) {
                0 => 32,
                n => n as i32,
            };
            let look = (settings::look(lead) as i32 + step).rem_euclid(n) as usize;
            settings::set_look(lead, look);
            crate::log(&format!("menu: {}'s look {look}", lead_name(lead)));
        }
        // It does nothing on a character's own body: the setting stays as it was.
        Item::Wardrobe(lead) if settings::body_theirs(lead) => {}
        Item::Wardrobe(lead) => {
            // Lucia's ON is what was AUTO: the wardrobe's things go on, an outfit the game makes
            // for Lucia herself does not.
            let on = if lead == 0 { Wardrobe::Auto } else { Wardrobe::On };
            let w = if settings::wardrobe(lead) == Wardrobe::Off { on } else { Wardrobe::Off };
            settings::set_wardrobe(lead, w);
            crate::log(&format!("menu: {}'s wardrobe {}", lead_name(lead), if w == Wardrobe::Off { "OFF" } else { "ON" }));
        }
        Item::Moves(lead) => {
            settings::set_moves(lead, (i32::from(settings::moves(lead)) + step).rem_euclid(3) as u8);
            crate::log(&format!("menu: {}'s moves: {}", lead_name(lead), ["their own", "the other lead's", "the character's"][settings::moves(lead) as usize]));
        }
        Item::Places => {
            settings::set_swap_places(!settings::swap_places());
            crate::log(&format!("menu: swap places {}", if settings::swap_places() { "ON" } else { "OFF" }));
        }
        Item::Mod => {
            settings::set_restore(!settings::restore());
            crate::log(&format!("menu: mod {}", if settings::restore() { "OFF" } else { "ON" }));
        }
        Item::OwnBody => {
            settings::set_own_body(!settings::own_body());
            crate::log(&format!("menu: characters' own bodies (very experimental) {}", if settings::own_body() { "ON" } else { "OFF" }));
        }
        Item::Voice => {
            settings::set_voice(!settings::voice());
            crate::log(&format!("menu: vicki voice {}", if settings::voice() { "ON" } else { "OFF" }));
        }
        Item::MenuKey => {
            CAPTURE.store(true, Relaxed);
            crate::log("menu: waiting for a new menu key");
        }
    }
}

/// The picker's groups: the name of each, and who is in it (their places in the lead's list).
type Groups = Vec<(&'static str, Vec<usize>)>;

fn group_name(lead: usize, group: Group) -> &'static str {
    match group {
        Group::Own | Group::Main => "Main cast",
        Group::Same => ["Women", "Men"][lead],
        Group::Unknown => "Others",
        Group::Other => ["Men, experimental on Lucia", "Women, experimental on Jason"][lead],
    }
}

/// The picker's groups for what is typed. Nothing typed: the characters last picked, then everyone,
/// the lead first. Something typed: the characters whose name has a word that begins with it, then
/// those whose name or id holds it, still by group. In each group those with a picture (`has`)
/// come before those without (of a search: among the better finds, then among the others).
fn groups(lead: usize, typed: &str, recent: &[usize], has: impl Fn(usize) -> bool) -> Groups {
    let q = typed.to_lowercase();
    let mut found: Vec<(bool, bool, usize)> = Vec::new();
    for (i, c) in settings::roster(lead).iter().enumerate() {
        let name = c.name.to_lowercase();
        let begins = q.is_empty() || name.split(' ').any(|word| word.starts_with(&q));
        if begins || name.contains(&q) || c.id.contains(&q) {
            found.push((!begins, !has(i), i));
        }
    }
    found.sort();
    let mut out = Vec::new();
    if q.is_empty() && !recent.is_empty() {
        out.push(("Recent", recent.to_vec()));
    }
    for group in [Group::Main, Group::Same, Group::Unknown, Group::Other] {
        let of = |i: usize| match settings::group(lead, i) {
            Group::Own => Group::Main,
            g => g,
        };
        let who: Vec<usize> = found.iter().map(|f| f.2).filter(|i| of(*i) == group).collect();
        if !who.is_empty() {
            out.push((group_name(lead, group), who));
        }
    }
    out
}

/// The character at a place of the grid: their group's name, and their place in the lead's list.
fn chosen_of(groups: &Groups, at: usize) -> Option<(&'static str, usize)> {
    groups.iter().flat_map(|g| g.1.iter().map(|i| (g.0, *i))).nth(at)
}

fn grid_of(groups: &Groups) -> Grid {
    Grid::new(&groups.iter().map(|g| g.1.len()).collect::<Vec<_>>())
}

/// The place of the picture of everyone in a lead's list (see `pics::place`).
fn picture_of(lead: usize, i: usize) -> Option<usize> {
    static OF: [OnceLock<Vec<Option<usize>>>; settings::LEADS] = [OnceLock::new(), OnceLock::new()];
    *OF[lead].get_or_init(|| settings::roster(lead).iter().map(|c| pics::place(c.id)).collect()).get(i)?
}

/// Who had a picture (by `pics::place`) when that was last asked, and the number `pics::order` had
/// then. The picker's order is made with this, so that it changes at one moment only, which the
/// place chosen can follow. Only the menu's thread uses it.
static PICTURED: Mutex<(usize, Vec<bool>)> = Mutex::new((0, Vec::new()));

/// Asks again who has a picture.
fn ask_pictured() {
    if let Ok(mut p) = PICTURED.lock() {
        *p = (pics::order(), pics::all_that_have());
    }
}

/// The picker's groups as they are shown now.
fn shown_groups(lead: usize) -> Groups {
    let pictured = PICTURED.lock().map(|p| p.1.clone()).unwrap_or_default();
    let has = |i| picture_of(lead, i).is_some_and(|at| pictured.get(at) == Some(&true));
    groups(lead, &query(), &settings::recent(lead), has)
}

fn query() -> String {
    QUERY.lock().map(|q| q.clone()).unwrap_or_default()
}

/// Puts the choice at a place of the grid, seen whole; `to_top`: with its row at the top.
fn choose(grid: &Grid, (at, column): (usize, usize), to_top: bool) {
    PICK_AT.store(at, Relaxed);
    PICK_COLUMN.store(column, Relaxed);
    PICK_SCROLL.store(grid.follow(at, PICK_SCROLL.load(Relaxed), to_top), Relaxed);
}

/// Puts the choice on a character, in the group of that name if they are in it.
fn choose_one(groups: &Groups, group: &str, who: usize) {
    let all = || groups.iter().flat_map(|g| g.1.iter().map(|i| (g.0, *i)));
    let at = all().position(|c| c == (group, who)).or_else(|| all().position(|c| c.1 == who)).unwrap_or(0);
    let grid = grid_of(groups);
    choose(&grid, (at, grid.column(at)), false);
}

/// Opens the picker for a lead, at the character the lead has now.
fn open_picker(lead: usize) {
    if let Ok(mut q) = QUERY.lock() {
        q.clear();
    }
    ask_pictured();
    WHEEL.store(0, Relaxed);
    PICK_SCROLL.store(0, Relaxed);
    choose_one(&shown_groups(lead), "", settings::character_index(lead));
    PICK.store(lead + 1, Relaxed);
}

/// Where text sits in the width given to it.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Left,
    Right,
    Middle,
}

type Font = *mut core::ffi::c_void;

/// What the menu is drawn with: a picture of our own, as large as the window gets, and the fonts.
/// Text is Windows' own (GDI); surfaces, circles and the characters' pictures are put into the
/// pixels by `cover`, which gives them smooth edges. Segoe UI throughout; the names and initials in
/// Bahnschrift, which ships with Windows 10 and later (without it Windows picks its own).
struct Draw {
    dc: HDC,
    picture: HBITMAP,
    before: HGDIOBJ,
    /// The picture's pixels: `MOST_HEIGHT` rows of `WIDTH`, as 0x00RRGGBB.
    bits: *mut u32,
    /// What is outside is not drawn (the grid's edges).
    clip: Cell<RECT>,
    title: Font,
    name: Font,
    name_small: Font,
    normal: Font,
    note: Font,
    small: Font,
    key: Font,
    /// For initials, by the size of the circle (as `pics::SIZES`).
    initials: [Font; 3],
}

const WHOLE: RECT = RECT { left: 0, top: 0, right: WIDTH, bottom: MOST_HEIGHT };

impl Draw {
    /// None when Windows has no room for another picture: nothing is drawn then.
    fn new(like: HDC) -> Option<Draw> {
        let font = |face: &str, size: i32, weight: i32| {
            let face = wide(&format!("{face}\0"));
            // SAFETY: a font of our own, deleted in `drop`. A height below zero is the size of the
            // letters in pixels.
            unsafe { CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, 5, 0, face.as_ptr()) }
        };
        // SAFETY: a picture of 32 bits a pixel, its rows from the top (the height below zero). Its
        // pixels are ours until it is deleted in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(like);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (WIDTH, -MOST_HEIGHT);
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
            let mut bits = std::ptr::null_mut();
            let picture = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if dc.is_null() || picture.is_null() || bits.is_null() {
                DeleteObject(picture);
                DeleteDC(dc);
                return None;
            }
            let before = SelectObject(dc, picture);
            SetBkMode(dc, TRANSPARENT as i32);
            Some(Draw {
                dc,
                picture,
                before,
                bits: bits.cast(),
                clip: Cell::new(WHOLE),
                title: font("Segoe UI", 14, 600),
                name: font("Bahnschrift SemiCondensed", 23, 600),
                name_small: font("Bahnschrift SemiCondensed", 20, 600),
                normal: font("Segoe UI", 14, 400),
                note: font("Segoe UI", 13, 400),
                small: font("Segoe UI", 12, 400),
                key: font("Segoe UI", 11, 400),
                initials: pics::SIZES.map(|d| font("Bahnschrift", d * 25 / 64, 400)),
            })
        }
    }

    /// Colours a rectangle with round corners: each pixel by `ink` (as 0x00RRGGBB, from its place
    /// in the picture), those a corner's curve goes through in part. A radius of half the side
    /// makes a circle.
    fn cover(&self, r: RECT, radius: i32, ink: impl Fn(i32, i32) -> u32) {
        let (clip, radius) = (self.clip.get(), radius.min((r.right - r.left) / 2).min((r.bottom - r.top) / 2).max(0) as f32);
        let (left, right) = (r.left.max(clip.left).max(0), r.right.min(clip.right).min(WIDTH));
        let (top, bottom) = (r.top.max(clip.top).max(0), r.bottom.min(clip.bottom).min(MOST_HEIGHT));
        if left >= right {
            return;
        }
        // How far a pixel's middle is into a corner, along one side.
        let into = |at: i32, from: i32, to: i32| {
            let at = at as f32 + 0.5;
            (from as f32 + radius - at).max(at - (to as f32 - radius)).max(0.0)
        };
        // SAFETY: what Windows has been told to draw is drawn before the pixels are touched.
        unsafe { GdiFlush() };
        for y in top..bottom {
            // SAFETY: the row and both its ends are within the picture (cut to it above).
            let row = unsafe { std::slice::from_raw_parts_mut(self.bits.add((y * WIDTH + left) as usize), (right - left) as usize) };
            let down = into(y, r.top, r.bottom);
            for (x, to) in (left..right).zip(row) {
                let across = if down > 0.0 { into(x, r.left, r.right) } else { 0.0 };
                let share = if across > 0.0 { ((radius - across.hypot(down) + 0.5).clamp(0.0, 1.0) * 256.0) as u32 } else { 256 };
                if share != 0 {
                    *to = mix(*to, ink(x, y), share);
                }
            }
        }
    }

    fn fill(&self, r: RECT, color: u32) {
        self.round(r, 0, color, None);
    }

    /// A rectangle with round corners, filled, with an edge of one pixel if one is given.
    fn round(&self, r: RECT, radius: i32, color: u32, edge: Option<u32>) {
        let mut r = r;
        let mut radius = radius;
        if let Some(edge) = edge {
            let edge = pixel(edge);
            self.cover(r, radius, |_, _| edge);
            r = RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom - 1 };
            radius -= 1;
        }
        let color = pixel(color);
        self.cover(r, radius, |_, _| color);
    }

    /// Draws only within `r`.
    fn within(&self, r: RECT, draw: impl FnOnce()) {
        self.clip.set(r);
        // SAFETY: on our own DC, put back as it was.
        unsafe {
            let saved = SaveDC(self.dc);
            IntersectClipRect(self.dc, r.left, r.top, r.right, r.bottom);
            draw();
            RestoreDC(self.dc, saved);
        }
        self.clip.set(WHOLE);
    }

    /// A character's round picture with its middle at `x`, `y`, in one of `pics::SIZES`: the one
    /// there is, or their initials. `ring`: the accent's, around the one chosen.
    fn face(&self, x: i32, y: i32, size: usize, picture: Option<usize>, name: &str, ring: bool) {
        let d = pics::SIZES[size];
        let around = |more: i32| RECT { left: x - d / 2 - more, top: y - d / 2 - more, right: x - d / 2 + d + more, bottom: y - d / 2 + d + more };
        if ring {
            self.round(around(4), d, ACCENT, None);
            self.round(around(2), d, PAGE, None);
        }
        let r = around(0);
        match picture.and_then(pics::get).and_then(|p| p.pixels(d)) {
            Some(px) => self.cover(r, d, |x, y| px.get(((y - r.top) * d + x - r.left) as usize).copied().unwrap_or(0)),
            None => {
                self.round(r, d, DISC, None);
                self.text(r, At::Middle, &initials(name), SECOND, self.initials[size]);
            }
        }
    }

    fn size(&self, s: &str, font: Font) -> (i32, i32) {
        let w = wide(s);
        let mut size = SIZE { cx: 0, cy: 0 };
        // SAFETY: measuring on our own DC.
        unsafe {
            SelectObject(self.dc, font);
            GetTextExtentPoint32W(self.dc, w.as_ptr(), w.len() as i32, &mut size);
        }
        (size.cx, size.cy)
    }

    /// Text in the middle of a box's height, at its left, its right or its middle; cut short with
    /// three dots if the box is too narrow for it. Returns the text's width.
    fn text(&self, r: RECT, at: At, s: &str, color: u32, font: Font) -> i32 {
        let room = r.right - r.left;
        let (mut s, (mut cx, cy)) = (s.to_string(), self.size(s, font));
        while cx > room && s.pop().is_some() {
            let short = format!("{}\u{2026}", s.trim_end());
            cx = self.size(&short, font).0;
            if cx <= room || s.is_empty() {
                s = short;
                break;
            }
        }
        let x = match at {
            At::Left => r.left,
            At::Right => r.right - cx,
            At::Middle => r.left + (room - cx) / 2,
        };
        let w = wide(&s);
        // SAFETY: drawing on our own DC.
        unsafe {
            SetTextColor(self.dc, color);
            TextOutW(self.dc, x, r.top + (r.bottom - r.top - cy) / 2, w.as_ptr(), w.len() as i32);
        }
        cx
    }

    /// The place chosen: a raised surface with a lighter top edge.
    fn raised(&self, r: RECT, radius: i32) {
        self.round(r, radius, SHINE, None);
        self.round(RECT { top: r.top + 1, ..r }, radius, RAISED, None);
    }

    fn key_width(&self, label: &str) -> i32 {
        (self.size(label, self.key).0 + 16).max(20)
    }

    /// A keycap with its top left at `x`, `y`. Returns the place after it.
    fn keycap(&self, x: i32, y: i32, label: &str) -> i32 {
        let w = self.key_width(label);
        let r = RECT { left: x, top: y, right: x + w, bottom: y + 20 };
        self.round(r, 5, RAISED, Some(SHINE));
        self.text(r, At::Middle, label, SECOND, self.key);
        x + w
    }

    /// Keycaps and what they do, from `x` on. Returns the place after it, 14 px further.
    fn hint(&self, x: i32, y: i32, keys: &[&str], what: &str) -> i32 {
        let mut x = x;
        for (n, key) in keys.iter().enumerate() {
            x = self.keycap(x + if n == 0 { 0 } else { 2 }, y, key);
        }
        x += 6;
        x + self.text(RECT { left: x, top: y, right: WIDTH, bottom: y + 20 }, At::Left, what, MUTED, self.small) + 14
    }

    /// The same, ending at `right`.
    fn hint_right(&self, right: i32, y: i32, keys: &[&str], what: &str) {
        let width: i32 = keys.iter().map(|k| self.key_width(k)).sum::<i32>() + 2 * (keys.len() as i32 - 1) + 6 + self.size(what, self.small).0;
        self.hint(right - width, y, keys, what);
    }

    /// A row: its name at the left, with what there is to warn of beside it, and what it is set to
    /// at the right; chosen, with the accent's tick and the steps at either side of the setting.
    fn row(&self, r: RECT, name: &str, caution: &str, value: &str, here: bool) {
        if here {
            self.raised(r, 8);
            let mid = (r.top + r.bottom) / 2;
            self.fill(RECT { left: r.left, top: mid - 8, right: r.left + 2, bottom: mid + 8 }, ACCENT);
        }
        let inner = RECT { left: r.left + 12, right: r.right - 12, ..r };
        let left = inner.left + self.text(inner, At::Left, name, if here { TEXT } else { SECOND }, self.normal);
        if !caution.is_empty() {
            self.text(RECT { left: left + 4, top: r.top + 2, ..inner }, At::Left, caution, CAUTION, self.small);
        }
        let mut right = inner.right;
        if here {
            right -= self.text(inner, At::Right, "\u{203A}", MUTED, self.normal) + 8;
        }
        right -= self.text(RECT { right, ..inner }, At::Right, value, TEXT, self.normal);
        if here {
            self.text(RECT { right: right - 8, ..inner }, At::Right, "\u{2039}", MUTED, self.normal);
        }
    }

    /// The whole menu as it is now.
    fn menu(&self) {
        self.fill(WHOLE, PAGE);
        self.round(RECT { bottom: height(), ..WHOLE }, 16, PAGE, Some(HAIR));
        self.fill(RECT { left: 1, top: HEAD_H - 1, right: WIDTH - 1, bottom: HEAD_H }, HAIR);
        match PICK.load(Relaxed) {
            0 => self.main(),
            n => self.picker(n - 1),
        }
    }

    fn head(&self, title: &str, keys: &[&str], what: &str) {
        self.text(RECT { left: EDGE, top: 0, right: WIDTH - 120, bottom: HEAD_H }, At::Left, title, TEXT, self.title);
        self.hint_right(WIDTH - EDGE, 14, keys, what);
    }

    /// The main screen: the cards, the line about the place chosen, the keys.
    fn main(&self) {
        let pad = PAD.load(Relaxed);
        let (places, cards, _) = layout();
        if pad {
            self.head("Protagonist Swap", &["RB", "\u{2192}"], "Close");
        } else {
            self.head("Protagonist Swap", &[settings::menu_key_name().as_str()], "Close");
        }
        for card in &cards {
            self.round(*card, 10, CARD, None);
        }
        let at = ROW.load(Relaxed).min(places.len() - 1);
        for (n, (item, r)) in places.iter().enumerate() {
            let here = n == at;
            let (name, value) = item_text(*item);
            let Item::Plays(lead) = *item else {
                self.row(*r, name, if *item == Item::OwnBody { "very experimental" } else { "" }, &value, here);
                continue;
            };
            if here {
                self.raised(*r, 8);
            }
            let c = settings::character(lead);
            let picture = picture_of(lead, settings::character_index(lead));
            self.face(r.left + 40, r.top + ROLE_H / 2, 1, picture, if c.key == 0 { lead_name(lead) } else { c.name }, here);
            // Beside the picture: the lead, with what there is to say of the character at the
            // right; under that the name, with how to change it when this is the place chosen.
            let inner = RECT { left: r.left + 82, top: r.top, right: r.right - 12, bottom: r.bottom };
            let top = RECT { top: r.top + 18, bottom: r.top + 34, ..inner };
            let used = self.text(top, At::Left, name, MUTED, self.small);
            let note = plays_note(lead);
            self.text(RECT { left: top.left + used + 12, ..top }, At::Right, note, CAUTION, self.small);
            let mut right = inner.right;
            if here {
                let key = if pad { "A" } else { "Enter" };
                let (y, width) = (if note.is_empty() { r.top + 29 } else { r.top + 37 }, self.key_width(key) + 6 + self.size("All", self.small).0);
                self.hint(right - width, y, &[key], "All");
                right -= width + 8;
            }
            self.text(RECT { top: r.top + 30, bottom: r.top + 58, right, ..inner }, At::Left, &value, TEXT, self.name);
        }
        let top = cards.last().map_or(HEAD_H, |c| c.bottom) + 12;
        // The narrower menu (400 wide, 2026-12-18) wraps a long help line onto a second line.
        let help = item_help(places[at].0);
        let (mut first, mut second) = (String::new(), String::new());
        for word in help.split(' ') {
            let line = if second.is_empty() && first.is_empty() { word.to_string() } else { format!("{first} {word}") };
            if second.is_empty() && self.size(&line, self.note).0 <= WIDTH - 2 * EDGE {
                first = line;
            } else if second.is_empty() {
                second = word.to_string();
            } else {
                second = format!("{second} {word}");
            }
        }
        self.text(RECT { left: EDGE, top, right: WIDTH - EDGE, bottom: top + 20 }, At::Left, &first, SECOND, self.note);
        self.text(RECT { left: EDGE, top: top + 17, right: WIDTH - EDGE, bottom: top + 37 }, At::Left, &second, SECOND, self.note);
        let y = top + 27 + if second.is_empty() { 0 } else { 17 };
        let x = self.hint(EDGE, y, &[if pad { "D-pad" } else { "\u{2191}\u{2193}" }], "Move");
        if let Item::Plays(_) = places[at].0 {
            let x = self.hint(x, y, &["\u{2190}\u{2192}"], "Main cast");
            self.hint(x, y, &[if pad { "A" } else { "Enter" }], "All characters");
        } else {
            self.hint(x, y, &["\u{2190}\u{2192}"], "Change");
        }
    }

    /// The picker: the search, the grid, who is chosen, the keys.
    fn picker(&self, lead: usize) {
        let (pad, roster, typed, groups) = (PAD.load(Relaxed), settings::roster(lead), query(), shown_groups(lead));
        let name_of = |i: usize| if i == 0 { ["Herself", "Himself"][lead] } else { roster.get(i).map_or("", |c| c.name) };
        let face = |x: i32, y: i32, size: usize, i: usize, ring: bool| {
            self.face(x, y, size, picture_of(lead, i), if i == 0 { lead_name(lead) } else { name_of(i) }, ring);
        };
        self.head(["Lucia plays as", "Jason plays as"][lead], &[if pad { "B" } else { "Esc" }], "Back");

        // The search: what is typed and the accent's caret, or the one word that says what it is.
        let search = RECT { left: 12, top: HEAD_H + 12, right: WIDTH - 12, bottom: HEAD_H + 48 };
        self.round(search, 8, RAISED, Some(HAIR));
        let inner = RECT { left: search.left + 12, right: search.right - 12, ..search };
        let grid = grid_of(&groups);
        let total = crate::roster::ALL.len();
        let count = if typed.is_empty() { total.to_string() } else { format!("{} of {total}", grid.len()) };
        let words = RECT { right: inner.right - self.text(inner, At::Right, &count, MUTED, self.small) - 12, ..inner };
        let caret = words.left + if typed.is_empty() { 0 } else { self.text(words, At::Left, &typed, TEXT, self.normal) + 1 };
        self.fill(RECT { left: caret, top: search.top + 10, right: caret + 1, bottom: search.bottom - 10 }, ACCENT);
        if typed.is_empty() {
            self.text(RECT { left: caret + 6, ..words }, At::Left, "Search", MUTED, self.normal);
        }

        let Some((_, who)) = chosen_of(&groups, PICK_AT.load(Relaxed)) else {
            self.text(RECT { left: 24, top: PICK_TOP, right: WIDTH, bottom: PICK_TOP + ROW_H }, At::Left, "Nobody by that name", SECOND, self.normal);
            self.picker_keys(pad);
            return;
        };
        let (at, scroll) = (PICK_AT.load(Relaxed), PICK_SCROLL.load(Relaxed));
        let view = RECT { left: 0, top: PICK_TOP, right: WIDTH, bottom: PICK_TOP + grid::VIEW_H };
        self.within(view, || {
            for row in &grid.rows {
                let (top, y) = (PICK_TOP + row.top() - scroll, PICK_TOP + row.y - scroll);
                if top >= view.bottom || y + grid::TILE_H <= view.top {
                    continue;
                }
                let Some((name, members)) = groups.get(row.group) else { continue };
                if row.first {
                    self.text(RECT { left: 24, top: top + 10, right: WIDTH - 24, bottom: top + 28 }, At::Left, name, MUTED, self.small);
                }
                // The row's place within its group is how far it is from the group's first row.
                let start = grid.rows.iter().find(|r| r.group == row.group).map_or(0, |r| row.from - r.from);
                for (n, i) in members.iter().skip(start).take(row.count).enumerate() {
                    let here = row.from + n == at;
                    let left = 12 + n as i32 * grid::TILE_W;
                    if here {
                        self.raised(RECT { left, top: y, right: left + grid::TILE_W, bottom: y + grid::TILE_H }, 10);
                    }
                    face(left + grid::TILE_W / 2, y + 40, 0, *i, here);
                    let label = RECT { left: left + 4, top: y + 78, right: left + grid::TILE_W - 4, bottom: y + 94 };
                    self.text(label, At::Middle, name_of(*i), if here { TEXT } else { SECOND }, self.small);
                }
            }
        });
        // Where in the list this is: a thin track with the part shown marked on it.
        if grid.height > grid::VIEW_H {
            let track = RECT { left: WIDTH - 9, top: view.top + 4, right: WIDTH - 5, bottom: view.bottom - 4 };
            self.round(track, 2, CARD, None);
            let span = track.bottom - track.top;
            let size = (span * grid::VIEW_H / grid.height).max(16);
            let top = track.top + (span - size) * scroll / (grid.height - grid::VIEW_H);
            self.round(RECT { top, bottom: top + size, ..track }, 2, SHINE, None);
        }

        // Who is chosen, larger, with what there is to say of them.
        let panel = RECT { left: 12, top: PICK_TOP + grid::VIEW_H + 8, right: WIDTH - 12, bottom: PICK_TOP + grid::VIEW_H + 72 };
        self.round(panel, 10, CARD, None);
        face(panel.left + 34, panel.top + 32, 2, who, false);
        let now = who == settings::character_index(lead);
        let upper = RECT { left: panel.left + 68, top: panel.top + 10, right: panel.right - 12, bottom: panel.top + 34 };
        let lower = RECT { top: panel.top + 38, bottom: panel.top + 54, ..upper };
        let used = if now { self.text(upper, At::Right, "Playing now", MUTED, self.small) + 12 } else { 0 };
        self.text(RECT { right: upper.right - used, ..upper }, At::Left, name_of(who), TEXT, self.name_small);
        // That someone cannot be worn is only known once they have been tried.
        let note = note_on(lead, who);
        let used = if note.is_empty() { 0 } else { self.text(lower, At::Right, note, CAUTION, self.small) + 12 };
        // The experimental groups' names say so already.
        let group = match group_name(lead, settings::group(lead, who)) {
            _ if who == 0 => ["As the game has her", "As the game has him"][lead],
            name => name.split(',').next().unwrap_or(name),
        };
        self.text(RECT { right: lower.right - used, ..lower }, At::Left, group, MUTED, self.small);
        self.picker_keys(pad);
    }

    fn picker_keys(&self, pad: bool) {
        let y = PICK_HEIGHT - 35;
        if pad {
            let x = self.hint(EDGE, y, &["D-pad"], "Move");
            let x = self.hint(x, y, &["X", "Y"], "Group");
            self.hint(x, y, &["A"], "Choose");
        } else {
            let x = self.hint(EDGE, y, &["A\u{2013}Z"], "Search");
            let x = self.hint(x, y, &["\u{2191}\u{2193}\u{2190}\u{2192}"], "Move");
            self.hint(x, y, &["Enter"], "Choose");
        }
    }
}

impl Drop for Draw {
    fn drop(&mut self) {
        // SAFETY: all of it is ours, and the picture is taken out of the DC before it goes. The DC
        // goes before the fonts, one of which it holds.
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteDC(self.dc);
            DeleteObject(self.picture);
            for f in [self.title, self.name, self.name_small, self.normal, self.note, self.small, self.key].into_iter().chain(self.initials) {
                DeleteObject(f);
            }
        }
    }
}

/// One of the colours above as a pixel of the picture (red and blue the other way round).
const fn pixel(color: u32) -> u32 {
    (color & 0xFF) << 16 | color & 0xFF00 | color >> 16 & 0xFF
}

/// A pixel with a share (of 256) of another over it.
fn mix(under: u32, over: u32, share: u32) -> u32 {
    let part = |mask: u32| ((under & mask) as u64 * (256 - share) as u64 + (over & mask) as u64 * share as u64) >> 8;
    (part(0xFF_00FF) as u32 & 0xFF_00FF) | (part(0x00_FF00) as u32 & 0x00_FF00)
}

/// What is shown for who has no picture: the first letters of the first two words of the name that
/// begin with a letter or (but for the "#2" of a second one by that name) a digit.
fn initials(name: &str) -> String {
    let first = |word: &str| word.trim_start_matches('(').chars().next().filter(|c| c.is_alphanumeric());
    name.split(' ').filter_map(first).take(2).flat_map(char::to_uppercase).collect()
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    let screen = unsafe { BeginPaint(hwnd, &mut ps) };
    // Drawn into a picture of our own and put on the window in one piece. Drawn straight onto the
    // window, each repaint (twice a second, and at every key) showed for a moment with only its
    // ground and cards on it: a slight flicker, seen with the redrawn menu on 2026-12-07.
    if let Some(d) = Draw::new(screen) {
        d.menu();
        unsafe { BitBlt(screen, 0, 0, WIDTH, MOST_HEIGHT, d.dc, 0, 0, SRCCOPY) };
    }
    unsafe { EndPaint(hwnd, &ps) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        unsafe { paint(hwnd) };
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// While the picker is open the mouse wheel moves in its list, and the game does not get it
/// (it would change the weapon). Placed only for as long as the picker is open.
unsafe extern "system" fn mouse_seen(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam as u32 == WM_MOUSEWHEEL && picking() && foreground_is_ours() {
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        WHEEL.fetch_add(i32::from((info.mouseData >> 16) as i16), Relaxed);
        return 1;
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// The game's window: the largest visible top-level window of this process that is not ours.
fn game_window() -> HWND {
    struct Find {
        pid: u32,
        ours: usize,
        best: HWND,
        area: i64,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> i32 {
        let f = unsafe { &mut *(lparam as *mut Find) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == f.pid && hwnd as usize != f.ours && unsafe { IsWindowVisible(hwnd) } != 0 {
            let mut r: RECT = unsafe { std::mem::zeroed() };
            unsafe { GetClientRect(hwnd, &mut r) };
            let area = i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
            if area > f.area {
                f.area = area;
                f.best = hwnd;
            }
        }
        1
    }
    let mut f = Find { pid: unsafe { GetCurrentProcessId() }, ours: OVERLAY.load(Relaxed), best: std::ptr::null_mut(), area: 0 };
    unsafe { EnumWindows(Some(each), &mut f as *mut Find as LPARAM) };
    f.best
}

fn foreground_is_ours() -> bool {
    let w = unsafe { GetForegroundWindow() };
    if w.is_null() {
        return false;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(w, &mut pid) };
    pid == unsafe { GetCurrentProcessId() }
}

/// The menu's thread: makes the window, then every 16 ms reads the keys and the pad.
pub fn run() {
    let class = wide("ProtagonistSwapMenu\0");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: unsafe { GetModuleHandleW(std::ptr::null()) },
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wc) };
    let title = wide("Protagonist Swap\0");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            WIDTH,
            MOST_HEIGHT,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            wc.hInstance,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        crate::log("menu: its window could not be made");
        return;
    }
    OVERLAY.store(hwnd as usize, Relaxed);
    unsafe { SetLayeredWindowAttributes(hwnd, 0, 242, LWA_ALPHA) };
    crate::log(&format!("menu ready: {} (or RB + D-pad Right on an Xbox pad) opens it", settings::menu_key_name()));

    let mut keys_before = [false; 6];
    // The "Menu key" row's wait (alpha 2.2): which keys were down last frame, and whether the
    // first frame of the wait has passed.
    let mut cap_before = [false; 256];
    let mut cap_armed = false;
    // Research (test 7): F6 starts a search of the game's memory (`wears::research_scan`).
    let mut f6_before = false;
    // The picker's other keys: Escape, Backspace, Page Up, Page Down, Space, then A to Z and 0 to 9.
    let mut more: Vec<u16> = vec![VK_ESCAPE, VK_BACK, VK_PRIOR, VK_NEXT, VK_SPACE];
    more.extend(0x41u16..=0x5A);
    more.extend(0x30u16..=0x39);
    let mut more_before = vec![false; more.len()];
    // How long each arrow (key or D-pad) has been held, in frames: a held one moves on.
    let mut held = [0u32; 4];
    let mut pad_before: u16 = 0;
    let mut shown = false;
    let mut frame = 0u64;
    let mut wheel_hook: *mut core::ffi::c_void = std::ptr::null_mut();
    // How many of the characters' pictures there were at the last look.
    let mut pictures = 0;
    // The height the window's round corners were last cut for.
    let mut cut_for = 0;
    loop {
        frame += 1;
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let front = foreground_is_ours();
        // The keyboard: edges of F5, the arrows and Enter (our own reads, not the hidden ones).
        let vks = [settings::menu_key(), VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN];
        let mut pressed = [false; 6];
        for (i, vk) in vks.iter().enumerate() {
            let down = unsafe { GetAsyncKeyState(i32::from(*vk)) } as u16 & 0x8000 != 0;
            pressed[i] = front && down && !keys_before[i];
            keys_before[i] = down;
        }
        let mut more_pressed = vec![false; more.len()];
        for (i, vk) in more.iter().enumerate() {
            let down = unsafe { GetAsyncKeyState(i32::from(*vk)) } as u16 & 0x8000 != 0;
            more_pressed[i] = front && down && !more_before[i];
            more_before[i] = down;
        }
        // The first Xbox pad that answers.
        let mut pad: u16 = 0;
        for user in 0..4 {
            let mut st: XINPUT_STATE = unsafe { std::mem::zeroed() };
            if unsafe { XInputGetState(user, &mut st) } == 0 {
                pad = st.Gamepad.wButtons;
                break;
            }
        }
        let pad_new = pad & !pad_before;
        pad_before = pad;
        let pad_on = |b: u16| front && pad_new & b != 0;
        // An arrow held: after a third of a second, one step every third frame. (Left and Right
        // only in the picker.)
        let arrows = [
            (VK_UP, XINPUT_GAMEPAD_DPAD_UP),
            (VK_DOWN, XINPUT_GAMEPAD_DPAD_DOWN),
            (VK_LEFT, XINPUT_GAMEPAD_DPAD_LEFT),
            (VK_RIGHT, XINPUT_GAMEPAD_DPAD_RIGHT),
        ];
        let again = std::array::from_fn::<bool, 4, _>(|i| {
            let down = unsafe { GetAsyncKeyState(i32::from(arrows[i].0)) } as u16 & 0x8000 != 0 || pad & arrows[i].1 != 0;
            held[i] = if front && down { held[i] + 1 } else { 0 };
            held[i] > 20 && held[i] % 3 == 0
        });
        let f6 = unsafe { GetAsyncKeyState(0x75) } as u16 & 0x8000 != 0;
        if front && f6 && !f6_before {
        }
        f6_before = f6;
        let pad_toggle = front && pad & XINPUT_GAMEPAD_RIGHT_SHOULDER != 0 && pad_new & XINPUT_GAMEPAD_DPAD_RIGHT != 0;
        // A menu key the picker also uses (a letter, a digit, Space, Backspace, Page Up/Down) is
        // the picker's while it is open: it types into the search, it does not close the menu.
        let key_is_pickers = picking() && more.contains(&settings::menu_key());
        let toggle = (pressed[0] && !key_is_pickers) || pad_toggle;
        let mut dirty = false;
        // The characters' pictures come in one after another.
        let now = pics::ready();
        if now != pictures {
            pictures = now;
            dirty = true;
        }
        // How it went with whom the leads were given last, if that is still who they play as.
        for lead in 0..settings::LEADS {
            let (key, status) = (settings::character(lead).key, crate::wears::status(lead));
            if key != 0 && key == settings::character(lead).key {
                tried(key, status);
            }
        }
        // The hints name the keys of what was used last.
        let by_pad = front && pad_new != 0;
        let by_keys = pressed.iter().any(|p| *p) || more_pressed.iter().any(|p| *p);
        if (by_pad || by_keys) && PAD.swap(by_pad, Relaxed) != by_pad {
            dirty = true;
        }
        if !capturing() {
            cap_armed = false;
        }
        if capturing() {
            // The "Menu key" row waits: the first key newly pressed becomes the menu key;
            // Escape (or B, or RB + D-pad Right) keeps the old one. The first frame only notes what
            // is held already. A key pressed with Alt, Ctrl or a Windows key held (Alt+Tab, Alt+F4)
            // is a shortcut, not a choice.
            let mut got = None;
            let mut cancel = more_pressed[0] || pad_on(XINPUT_GAMEPAD_B) || pad_toggle;
            let mods = [0x11, 0x12, 0x5B, 0x5C].iter().any(|vk| unsafe { GetAsyncKeyState(*vk) } as u16 & 0x8000 != 0);
            for vk in 0x08u16..=0xFE {
                let down = unsafe { GetAsyncKeyState(i32::from(vk)) } as u16 & 0x8000 != 0;
                let edge = cap_armed && front && !mods && down && !cap_before[usize::from(vk)];
                cap_before[usize::from(vk)] = down;
                if edge {
                    if vk == 0x1B {
                        cancel = true;
                    } else if got.is_none() && settings::key_allowed(vk) {
                        got = Some(vk);
                    }
                }
            }
            cap_armed = true;
            if let Some(k) = got {
                settings::set_menu_key(k);
                // The new key is held right now: not a press of the menu key.
                keys_before[0] = true;
                CAPTURE.store(false, Relaxed);
                crate::log(&format!("menu: the menu key is now {}", settings::menu_key_name()));
                dirty = true;
            } else if cancel {
                CAPTURE.store(false, Relaxed);
                dirty = true;
            }
        } else if toggle {
            let open = !OPEN.load(Relaxed);
            OPEN.store(open, Relaxed);
            if open {
                pics::start();
            }
            PICK.store(0, Relaxed);
            dirty = true;
        } else if picking() {
            // The picker: letters and digits go into the search, the arrows and the wheel move
            // among the characters it leaves, Enter or A takes one, Escape or B goes back.
            let lead = PICK.load(Relaxed) - 1;
            // Once it is known who has a picture those go first: the choice stays on who it was on.
            if PICTURED.lock().is_ok_and(|p| p.0 != pics::order()) {
                let was = chosen_of(&shown_groups(lead), PICK_AT.load(Relaxed));
                ask_pictured();
                if let Some((group, who)) = was {
                    choose_one(&shown_groups(lead), group, who);
                }
                dirty = true;
            }
            let mut typed = query();
            let before = typed.clone();
            if more_pressed[1] {
                typed.pop();
            }
            if more_pressed[4] && !typed.is_empty() && typed.len() < 24 {
                typed.push(' ');
            }
            for (i, vk) in more.iter().enumerate().skip(5) {
                if more_pressed[i] && typed.len() < 24 {
                    typed.push((*vk as u8 as char).to_ascii_lowercase());
                }
            }
            if typed != before {
                if let Ok(mut q) = QUERY.lock() {
                    q.clone_from(&typed);
                }
                PICK_SCROLL.store(0, Relaxed);
                choose(&grid_of(&shown_groups(lead)), (0, 0), false);
                dirty = true;
            }
            // The wheel: a row a notch (of 120); finer wheels add up to it.
            let turned = WHEEL.load(Relaxed) / 120;
            WHEEL.fetch_sub(turned * 120, Relaxed);
            let rows = if turned > 0 { Move::Up } else { Move::Down };
            let moves = [
                (pressed[1] || pad_on(XINPUT_GAMEPAD_DPAD_UP) || again[0], Move::Up),
                (pressed[2] || pad_on(XINPUT_GAMEPAD_DPAD_DOWN) || again[1], Move::Down),
                (pressed[3] || pad_on(XINPUT_GAMEPAD_DPAD_LEFT) || again[2], Move::Left),
                (pressed[4] || pad_on(XINPUT_GAMEPAD_DPAD_RIGHT) || again[3], Move::Right),
                (more_pressed[2], Move::PageUp),
                (more_pressed[3], Move::PageDown),
                (pad_on(XINPUT_GAMEPAD_X), Move::GroupBefore),
                (pad_on(XINPUT_GAMEPAD_Y), Move::GroupAfter),
            ];
            let moves = moves.into_iter().filter(|m| m.0).map(|m| m.1).chain((0..turned.abs().min(100)).map(|_| rows));
            let groups = shown_groups(lead);
            let grid = grid_of(&groups);
            for go in moves {
                let to = grid.step(PICK_AT.load(Relaxed), PICK_COLUMN.load(Relaxed), go);
                choose(&grid, to, matches!(go, Move::GroupBefore | Move::GroupAfter));
                dirty = true;
            }
            if pressed[5] || pad_on(XINPUT_GAMEPAD_A) {
                if let Some((_, i)) = chosen_of(&groups, PICK_AT.load(Relaxed)) {
                    settings::set_character(lead, i);
                    crate::log(&format!("menu: {} plays as {} (picked from the grid)", lead_name(lead), settings::character(lead).name));
                }
                PICK.store(0, Relaxed);
                dirty = true;
            } else if more_pressed[0] || pad_on(XINPUT_GAMEPAD_B) {
                PICK.store(0, Relaxed);
                dirty = true;
            }
        } else if OPEN.load(Relaxed) {
            let list = items();
            let row = ROW.load(Relaxed).min(list.len() - 1);
            let item = list[row];
            if pressed[1] || pad_on(XINPUT_GAMEPAD_DPAD_UP) || again[0] {
                ROW.store((row + list.len() - 1) % list.len(), Relaxed);
                dirty = true;
            }
            if pressed[2] || pad_on(XINPUT_GAMEPAD_DPAD_DOWN) || again[1] {
                ROW.store((row + 1) % list.len(), Relaxed);
                dirty = true;
            }
            if pressed[3] || pad_on(XINPUT_GAMEPAD_DPAD_LEFT) {
                change(item, -1);
                dirty = true;
            }
            if pressed[4] || pad_on(XINPUT_GAMEPAD_DPAD_RIGHT) {
                change(item, 1);
                dirty = true;
            }
            if pressed[5] || pad_on(XINPUT_GAMEPAD_A) {
                // On "plays as": the picker. On anything else: the same as Right.
                match item {
                    Item::Plays(lead) => open_picker(lead),
                    _ => change(item, 1),
                }
                dirty = true;
            }
        }
        // The wheel is ours only while the picker is open.
        if picking() && wheel_hook.is_null() {
            wheel_hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_seen), GetModuleHandleW(std::ptr::null()), 0) };
        } else if !picking() && !wheel_hook.is_null() {
            unsafe { UnhookWindowsHookEx(wheel_hook) };
            wheel_hook = std::ptr::null_mut();
        }
        // Shown while open and the game is in front; placed over the game window's top left.
        let want = OPEN.load(Relaxed) && front;
        if want {
            let game = game_window();
            let mut p = POINT { x: 12, y: 12 };
            if !game.is_null() {
                unsafe { ClientToScreen(game, &mut p) };
            }
            let h = height();
            if h != cut_for {
                // The window's own shape: round corners, for the height it has now. The region
                // is the window's from here on.
                unsafe { SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, WIDTH + 1, h + 1, 32, 32), 1) };
                cut_for = h;
                dirty = true;
            }
            unsafe { SetWindowPos(hwnd, HWND_TOPMOST, p.x, p.y, WIDTH, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
            // Also twice a second: what is known of a character (its looks, whether it can be
            // worn) comes in from the game's thread after the choice.
            if dirty || !shown || frame % 30 == 0 {
                unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
            }
        } else if shown {
            unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
        shown = want;
        // Sixteen milliseconds, or less when a message is waiting (the wheel's come as messages
        // to this thread, and the mouse is held up until each is answered).
        unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 16, QS_ALLINPUT) };
    }
}

#[cfg(test)]
mod tests;

/// PRIVATE build: the "Vicki voice" row's help line.
#[cfg(test)]
mod private_tests {
    use super::*;

    #[test]
    fn voice_help_lines() {
        assert_eq!(voice_help(true, false, "lucia"), "Only while Lucia plays as Vicki");
        assert_eq!(voice_help(true, false, "mandy"), "Only while Lucia plays as Vicki");
        assert_eq!(voice_help(true, true, "vicki"), "Only while the mod is on");
        assert!(voice_help(true, false, "vicki").starts_with("Vicki's voice"));
        assert_eq!(voice_help(false, false, "vicki"), "Lucia's lines in her own voice");
    }
}
