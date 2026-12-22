//! Tests of the picker's groups, and the harness that makes pictures of the menu: the menu's own
//! drawing code, without a window and without the game.

use std::path::PathBuf;

use super::*;
use crate::grid::tests::Random;

/// Who is in the grid for a search, and that they are in the order meant.
fn checked(lead: usize, typed: &str, has: &dyn Fn(usize) -> bool) -> Groups {
    let g = groups(lead, typed, &settings::recent(lead), has);
    let roster = settings::roster(lead);
    for (name, who) in g.iter().filter(|g| g.0 != "Recent") {
        let rank = |i: usize| {
            let word = typed.is_empty() || roster[i].name.to_lowercase().split(' ').any(|w| w.starts_with(typed));
            (!word, !has(i), i)
        };
        assert!(who.windows(2).all(|w| rank(w[0]) < rank(w[1])), "{typed:?} {name}");
    }
    g
}

#[test]
fn everyone_is_in_the_grid_once() {
    for lead in 0..settings::LEADS {
        let mut all: Vec<usize> = checked(lead, "", &|i| i % 3 == 0).into_iter().flat_map(|g| g.1).collect();
        all.sort();
        assert_eq!(all, (0..settings::roster(lead).len()).collect::<Vec<_>>());
    }
}

#[test]
fn moves_through_random_searches() {
    let mut r = Random(0x0123_4567_89AB_CDEF);
    let letters: Vec<char> = "abcdefghijklmnopqrstuvwxyz0123456789 ".chars().collect();
    let mut sizes = std::collections::BTreeSet::new();
    for n in 0..400 {
        let lead = n % 2;
        // Half of them pieces of real names, half anything.
        let typed: String = if n % 4 < 2 {
            let name: Vec<char> = settings::roster(lead)[r.below(300)].name.to_lowercase().chars().collect();
            let from = r.below(name.len());
            name[from..(from + 1 + r.below(4)).min(name.len())].iter().collect()
        } else {
            (0..1 + r.below(2)).map(|_| letters[r.below(letters.len())]).collect()
        };
        let salt = r.below(5) + 2;
        let g = checked(lead, &typed, &|i| i % salt == 0);
        let counts: Vec<usize> = g.iter().map(|g| g.1.len()).collect();
        sizes.insert(counts.iter().sum::<usize>());
        crate::grid::tests::check(&counts);
    }
    assert!(sizes.contains(&0) && sizes.contains(&1) && sizes.len() > 20, "{sizes:?}");
    for lead in 0..2 {
        crate::grid::tests::check(&checked(lead, "", &|_| false).iter().map(|g| g.1.len()).collect::<Vec<_>>());
    }
}

#[test]
fn initials_of_names() {
    for (name, want) in [("Vicki", "V"), ("Boobie Ike", "BI"), ("Chester #2", "C"), ("Ricky (Billy's Gang)", "RB"), ("Dr. Bill", "DB"), ("Andr\u{e9}s", "A"), ("\u{c9}lan", "\u{c9}"), ("", "")] {
        assert_eq!(initials(name), want);
    }
}

#[test]
fn who_has_no_outfits_is_remembered() {
    let (who, c) = settings::roster(0).iter().enumerate().find(|(i, c)| c.id == "tyler" && *i > 0).unwrap();
    assert_eq!(note_on(0, who), "Experimental");
    tried(c.key, crate::wears::NOT_YET);
    assert_eq!(note_on(0, who), "Experimental");
    (0..2).for_each(|_| tried(c.key, crate::wears::NO_LOOKS));
    assert_eq!((note_on(0, who), NO_OUTFITS.lock().unwrap().len()), (CANNOT, 1));
    tried(c.key, crate::wears::READY);
    assert_eq!(note_on(0, who), "Experimental");
}

#[test]
fn the_whole_menu_fits() {
    assert!(layout().2 <= MOST_HEIGHT && PICK_HEIGHT <= MOST_HEIGHT);
    // With both leads as someone, which is the tallest it gets: 12 px from the top of a 720p screen.
    let tallest = HEAD_H + 8 + 2 * (8 + ROLE_H + 3 * ROW_H + 8) + (8 + 4 * ROW_H + 8) + FOOT_H;
    assert!(12 + tallest <= 720, "{tallest}");
}

/// The menu as it is now, as a PNG.
fn shot(name: &str) -> Vec<u32> {
    let d = Draw::new(std::ptr::null_mut()).unwrap();
    d.menu();
    unsafe { GdiFlush() };
    let px = unsafe { std::slice::from_raw_parts(d.bits, (WIDTH * height()) as usize) }.to_vec();
    if let Some(dir) = std::env::var_os("PSWAP_SHOTS") {
        let rgba: Vec<[u8; 4]> = px.iter().map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
        std::fs::write(PathBuf::from(dir).join(name), crate::shots::png(&rgba, WIDTH as usize)).unwrap();
    }
    px
}

/// Pictures of the menu into the folder PSWAP_SHOTS, with the characters' pictures of the game in
/// PSWAP_TEST_GAME_DIR (read only):
/// `cargo test --release -- --ignored --exact ui::tests::shots --nocapture`
#[test]
#[ignore = "needs PSWAP_SHOTS and PSWAP_TEST_GAME_DIR"]
fn shots() {
    let place = |lead: usize, id: &str| settings::roster(lead).iter().position(|c| c.id == id).unwrap();
    let game = PathBuf::from(std::env::var_os("PSWAP_TEST_GAME_DIR").unwrap());
    let go = |m: Move| {
        let grid = grid_of(&shown_groups(PICK.load(Relaxed) - 1));
        choose(&grid, grid.step(PICK_AT.load(Relaxed), PICK_COLUMN.load(Relaxed), m), matches!(m, Move::GroupBefore | Move::GroupAfter));
    };
    let search = |typed: &str| {
        *QUERY.lock().unwrap() = typed.into();
        PICK_SCROLL.store(0, Relaxed);
        choose(&grid_of(&shown_groups(PICK.load(Relaxed) - 1)), (0, 0), false);
    };
    OPEN.store(true, Relaxed);

    // Before the pictures are there, and without any.
    shot("main-themselves-no-pictures.png");
    open_picker(0);
    shot("grid-no-pictures.png");
    PICK.store(0, Relaxed);

    let report = pics::load(None, std::iter::once(("the test", game)));
    println!("{}", report.lines.join("\n"));
    assert_eq!(report.from_game, 75);
    shot("main-themselves.png");

    settings::set_character(0, place(0, "vicki"));
    settings::set_look(0, 3);
    settings::set_wardrobe(0, Wardrobe::Auto);
    settings::set_character(1, place(1, "raul"));
    settings::set_wardrobe(1, Wardrobe::On);
    shot("main-menu.png");
    ROW.store(items().len() - 1, Relaxed);
    shot("main-menu-last-row.png");
    ROW.store(0, Relaxed);
    PAD.store(true, Relaxed);
    shot("main-menu-pad.png");

    open_picker(0);
    shot("grid-top-pad.png");
    PAD.store(false, Relaxed);
    shot("grid-top.png");
    go(Move::GroupAfter);
    (0..2).for_each(|_| go(Move::Right));
    shot("grid-main-cast.png");
    (0..7).for_each(|_| go(Move::Down));
    shot("grid-scrolled.png");
    (0..3).for_each(|_| go(Move::GroupAfter));
    shot("grid-men-on-lucia.png");
    (0..200).for_each(|_| go(Move::Down));
    shot("grid-end.png");
    search("ma");
    shot("grid-search.png");
    search("bi");
    shot("grid-search-two-words.png");
    let tyler = settings::roster(0).iter().find(|c| c.id == "tyler").unwrap().key;
    tried(tyler, crate::wears::NO_LOOKS);
    search("tyler");
    shot("grid-cannot-be-worn.png");
    tried(tyler, crate::wears::READY);
    search("zzz");
    shot("grid-search-nobody.png");
    open_picker(1);
    shot("grid-jason.png");
    PICK.store(0, Relaxed);

    // Drawn again, it is the same to the pixel; and how long it takes.
    open_picker(0);
    let (a, began) = (shot("grid-top.png"), std::time::Instant::now());
    for _ in 0..50 {
        Draw::new(std::ptr::null_mut()).unwrap().menu();
    }
    println!("the grid drawn 50 times: {:?} each", began.elapsed() / 50);
    assert!(a == shot("grid-top.png"));
}
