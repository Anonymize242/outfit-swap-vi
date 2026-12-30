//! Outfit Swap: swap into the clothes of a grown person who is down, and leave them in plain
//! underwear. The first test for a disguise mod: it shows whether other people's clothes fit.

#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

mod clothing;
mod kit;
mod list;
mod wheel;
mod logic;
mod mission;
mod sets;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use clothing::Clothing;
use logic::{Item, Part, Sex};
use viper::appearance::{Item as Garment, Outfit};
use viper::button_prompt::ButtonPrompt;
use viper::controls::{self, Control};
use viper::menu::{Event, Menu, MenuHandler, Page, Row};
use viper::ped_state::DeathState;
use viper::{Flow, Game, Key, Mod, PadButton, Ped, Result, ScriptHandle};

use viper_rt::{pad, win32};

#[cfg(not(test))]
viper::register!(register);

const PROMPT: &str = "take_outfit";
const WHEEL: [Control; 2] = [Control::named("INPUT_OPEN_WHEEL_MENU"), Control::named("INPUT_SELECT_WEAPON")];
const WHEEL_EVERY_MS: u64 = 30;
/// A tap of the button isn't the wheel. The wheel also needs a moment to replace what it said last.
const WHEEL_MS: u64 = 400;
/// Outfits in the bag, for each character.
const BAG: usize = 12;
/// How long the clothes of an outfit may take to load.
const LOAD_MS: u64 = 12_000;
const LOOK_EVERY_MS: u64 = 300;
/// How many people with nothing left to take are remembered.
const BARE: usize = 32;
/// How near someone must lie, in metres.
const REACH: f32 = 2.5;
/// How often, and how many times, the new clothes are checked for having stayed on.
const CHECK_MS: u64 = 5_000;
const CHECKS: u32 = 36;
const DRESSED_EVERY_MS: u64 = 3_000;

/// The game's usual variant of a piece.
const USUAL: u32 = 0x44E2_1C90;
/// Plain underwear. Of each list the first the game has and accepts is worn.
const BOXERS_MAN: &[u32] = &[0x4F17_7835, 0x4AC6_4515, 0x68A6_C9BE];
const BOXERS_WOMAN: &[u32] = &[0xCFA2_D15F, 0x3EF1_371F, 0xAFEA_D15F, 0xD211_2DA1];
const SPORTS_BRA: &[u32] = &[0xC83C_ACB1, 0x4461_F163, 0xC2D0_6E11];

struct State {
    /// Leaves them in underwear.
    strip: bool,
    /// Also takes clothes made for the other sex.
    any_body: bool,
    busy: bool,
    /// Counts swaps, so an older check of the clothes ends.
    turn: u32,
    /// How often in a row the flippers were put back.
    feet: u32,
    /// Keep the clothes the player has on loaded.
    holds: Vec<u16>,
    /// The menu opens at the bag.
    from_wheel: bool,
    /// Outfits can be flicked through on the open wheel.
    quick: bool,
    /// Puts the last outfit back on when the game leaves the player half dressed.
    keep_on: bool,
    /// The wheel is open.
    wheel: bool,
    /// The hanger is highlighted on it.
    hanger: bool,
    flick: Flick,
    /// The outfits next to the open wheel.
    list: list::List,
    /// The outfit's name in the game's hint box, when the list can't be shown.
    told: String,
    /// People with nothing left to take, the latest last.
    bare: Vec<ScriptHandle>,
}

/// The outfits to choose from while the wheel is open, and the one chosen.
#[derive(Default)]
struct Flick {
    /// Read when the wheel opens. Without clothes: the player's own.
    list: Option<Vec<(String, Option<Vec<Item>>)>>,
    at: Option<usize>,
}

type Shared = Rc<RefCell<State>>;

fn tell(g: &Game<'_>, text: &str) {
    viper::log!("{text}");
    let _ = g.notify(text);
}

fn worn(g: &Game<'_>, ped: &Ped<'_>) -> Result<Vec<Item>> {
    let o = Outfit::of(g, ped)?;
    let items = o.items(g).iter().map(|i| (i.hash, i.variant)).collect();
    o.release(g);
    Ok(items)
}

/// An outfit of these pieces, without those the game refuses; also how many it refused.
fn outfit(g: &Game<'_>, items: &[Item]) -> Result<(Outfit, usize)> {
    let o = Outfit::new(g)?;
    let mut refused = 0;
    for &(hash, variant) in items {
        if let Err(e) = o.add(g, Garment { hash, variant }) {
            viper::log!("  piece {hash:08x}:{variant:08x} refused: {e}");
            refused += 1;
        }
    }
    Ok((o, refused))
}

/// Dresses someone; `done` gets what they wear in the end.
fn dress(g: &Game<'_>, who: &Ped<'_>, items: &[Item], done: impl FnOnce(&Game<'_>, Vec<Item>) + 'static) -> Result<()> {
    let handle = who.handle()?;
    let (o, _) = outfit(g, items)?;
    let r = o.apply(g, who, move |g, r| {
        let now = g.ped_from_handle(handle).and_then(|p| worn(g, &p).ok()).unwrap_or_default();
        viper::log!("dressed: {r:?}, now {} pieces", now.len());
        done(g, now);
        Ok(())
    });
    o.release(g);
    r
}

fn is_down(p: &Ped<'_>) -> bool {
    matches!(p.death_state(), Ok(DeathState::Downed | DeathState::Dying | DeathState::Dead))
}

/// Remembers that this person has nothing left to take.
fn mark_bare(state: &Shared, who: ScriptHandle) {
    let bare = &mut state.borrow_mut().bare;
    if !bare.contains(&who) {
        if bare.len() >= BARE {
            bare.remove(0);
        }
        bare.push(who);
    }
}

/// A grown person with clothes to take lying next to the player, never Jason or Lucia.
fn nearest<'g>(state: &Shared, g: &'g Game<'_>) -> Option<(Ped<'g>, Sex)> {
    let me = g.player().ok()?;
    if hindered(g, &me) || !matches!(me.vehicle(), Ok(None)) {
        return None;
    }
    g.nearby_peds(REACH).ok()?.into_iter().find_map(|p| {
        if !is_down(&p) || !matches!(p.vehicle(), Ok(None)) || p.handle().is_ok_and(|h| state.borrow().bare.contains(&h)) {
            return None;
        }
        let (rig, sex) = clothing::grown(p.model().ok()?)?;
        (!logic::LEADS.contains(&rig)).then_some((p, sex))
    })
}

fn own_key(who: u64) -> String {
    format!("own_{who:x}")
}

fn last_key(who: u64) -> String {
    format!("last_{who:x}")
}

/// The clothes the player was last properly dressed in.
fn seen_key(who: u64) -> String {
    format!("seen_{who:x}")
}

fn decent(c: &Clothing, items: &[Item]) -> bool {
    logic::decent(&items.iter().map(|i| c.kind(i.0)).collect::<Vec<_>>())
}

fn stored(g: &Game<'_>, key: &str) -> Option<Vec<Item>> {
    logic::from_text(&g.store().get(key)?).filter(|i| !i.is_empty())
}

/// Plain underwear the game has for this body; `None` unless it covers all it should.
fn plain(g: &Game<'_>, c: &Clothing, sex: Sex) -> Option<Vec<Item>> {
    let lists: &[&[u32]] = match sex {
        Sex::Man => &[BOXERS_MAN],
        Sex::Woman => &[BOXERS_WOMAN, SPORTS_BRA],
    };
    let o = Outfit::new(g).ok()?;
    let found: Option<Vec<Item>> = lists
        .iter()
        .map(|l| {
            let fits = |h: &&u32| c.has(**h) && o.add(g, Garment { hash: **h, variant: USUAL }).is_ok();
            l.iter().find(fits).map(|&h| (h, USUAL))
        })
        .collect();
    o.release(g);
    found
}

fn list(c: &Clothing, what: &str, items: &[Item]) {
    viper::log!("{what}: {} pieces", items.len());
    for &(h, v) in items {
        viper::log!("  {h:08x}:{v:08x} kind {:08x} {:?}", c.kind(h), c.part(h));
    }
}

/// Below this height (the sea is at 0) an air tank isn't swapped for an outfit without one.
const DEEP: f32 = -1.5;

/// Slower than this (in m/s), a vehicle counts as stopped.
const STOPPED: f32 = 0.5;

/// In a vehicle that moves, or can't be read.
fn moving(me: &Ped<'_>) -> bool {
    match me.vehicle() {
        Ok(None) => false,
        Ok(Some(v)) => !v.speed().is_ok_and(|s| s.abs() < STOPPED),
        Err(_) => true,
    }
}

/// Whether something keeps the player from changing clothes.
fn hindered(g: &Game<'_>, me: &Ped<'_>) -> bool {
    g.cutscene_active() || is_down(me) || moving(me)
}

fn bag_key(who: u64, slot: usize) -> String {
    format!("bag_{who:x}_{slot}")
}

fn name_key(who: u64, slot: usize) -> String {
    format!("bagname_{who:x}_{slot}")
}

/// A character's outfits in the bag: slot, name, clothes.
fn bag(g: &Game<'_>, who: u64) -> Vec<(usize, String, Vec<Item>)> {
    (0..BAG)
        .filter_map(|n| Some((n, g.store().get(&name_key(who, n))?, stored(g, &bag_key(who, n))?)))
        .collect()
}

/// Puts clothes in the bag, unless they are in it already.
fn pack(g: &Game<'_>, c: &Clothing, who: u64, clothes: &[Item]) -> Packed {
    let bag = bag(g, who);
    if bag.iter().any(|b| logic::same(&b.2, clothes)) {
        return Packed::Already;
    }
    let Some(slot) = (0..BAG).find(|n| !bag.iter().any(|b| b.0 == *n)) else { return Packed::Full };
    let taken: Vec<String> = bag.iter().map(|b| b.1.clone()).collect();
    let r = g
        .store()
        .set(&name_key(who, slot), logic::unused(c.title(clothes).0, &taken))
        .and_then(|()| g.store().set(&bag_key(who, slot), logic::to_text(clothes)));
    viper::log!("bag slot {slot}: {r:?}");
    if r.is_ok() { Packed::Yes } else { Packed::Full }
}

/// Gives outfits named by an older version the names they get now, once their pieces are loaded.
/// Names the player chose stay.
fn name_again(g: &Game<'_>, c: &Clothing, who: u64) {
    let bag = bag(g, who);
    let mut taken: Vec<String> = bag.iter().map(|b| b.1.clone()).collect();
    for (at, (slot, name, clothes)) in bag.iter().enumerate() {
        if !clothes.iter().all(|i| c.has(i.0)) {
            continue;
        }
        let (now, old) = c.title(clothes);
        if *name == old && now != old {
            taken[at] = logic::unused(now, &taken);
            let r = g.store().set(&name_key(who, *slot), taken[at].clone());
            viper::log!("bag slot {slot}: {name} is now {}: {r:?}", taken[at]);
        }
    }
}

/// Asks for a new name for an outfit.
fn rename(g: &Game<'_>, who: u64, slot: usize, name: &str) -> Result<()> {
    g.ask_text("Outfit name", name, move |g, answer| {
        let text = answer.as_deref().map(str::trim).unwrap_or_default();
        if !text.is_empty() {
            g.store().set(&name_key(who, slot), text)?;
            tell(g, &format!("Renamed: {text}"));
        }
        Ok(())
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Packed {
    Yes,
    Already,
    Full,
}

fn clothes_of(c: &Clothing, items: &[Item]) -> Vec<Item> {
    items.iter().copied().filter(|i| c.part(i.0) == Part::Clothes).collect()
}

/// Asks the game to keep these pieces loaded.
fn hold(clothes: &[Item]) -> Vec<u16> {
    let pieces: Vec<u32> = clothes.iter().map(|i| i.0).collect();
    let sets = sets::having(&pieces);
    let words: Vec<u16> = sets.iter().filter_map(|&s| sets::start(s)).collect();
    viper::log!("{} of {} clothing sets asked for", words.len(), sets.len());
    words
}

fn let_go(words: Vec<u16>) {
    words.into_iter().for_each(sets::stop);
}

/// Dresses the player in these clothes, over their own body and underwear. The game must know all
/// of them. `holds`: what keeps them loaded; kept while they are worn. `done` runs if they fit.
fn wear(
    state: &Shared,
    g: &Game<'_>,
    c: Clothing,
    clothes: Vec<Item>,
    holds: Vec<u16>,
    saved: bool,
    done: impl FnOnce(&Game<'_>, &Clothing) + 'static,
) -> Result<()> {
    let r = (|| {
        let me = g.player()?;
        let who = me.model()?;
        let i_wear = worn(g, &me)?;
        list(&c, "you wear", &i_wear);
        // A saved outfit goes on as it was saved. The one top that stays on is a woman's, over an outfit
        // that has none; scuba gear is complete.
        let bare_top = saved && (c.has_tank(&clothes) || matches!(clothing::grown(who), Some((_, Sex::Man))));
        let Some(look) = logic::dressed_as(&i_wear, &clothes, bare_top, |h| c.part(h), |h| c.cover(h)) else {
            return Err(viper::Error::Refused("there are no clothes"));
        };
        if me.position()?.z < DEEP && c.has_tank(&i_wear) && !c.has_tank(&look) {
            return Err(viper::Error::Refused("you need your air tank down here"));
        }
        // Another set of borrowed clothes doesn't replace the player's own.
        let last = stored(g, &last_key(who.hash())).filter(|_| stored(g, &own_key(who.hash())).is_some());
        if decent(&c, &i_wear) && logic::is_own(&i_wear, last.as_deref(), |h| c.part(h)) {
            g.store().set(&own_key(who.hash()), logic::to_text(&i_wear))?;
        }
        Ok((me, who, i_wear, look))
    })();
    let (me, who, i_wear, look) = match r {
        Ok(r) => r,
        Err(e) => {
            let_go(holds);
            return Err(e);
        }
    };
    let turn = {
        let mut st = state.borrow_mut();
        st.busy = true;
        st.turn += 1;
        st.turn
    };
    let shared = state.clone();
    let look_kept = look.clone();
    let kept = holds.clone();
    let r = dress(g, &me, &look, move |g, now| {
        shared.borrow_mut().busy = false;
        let taken: Vec<u32> = clothes.iter().map(|i| i.0).collect();
        let got = taken.iter().filter(|h| now.iter().any(|n| n.0 == **h)).count();
        viper::log!("you got {got} of {} pieces", taken.len());
        let want = logic::covered(&look_kept, |h| c.cover(h));
        if got == 0 || !logic::as_covered(logic::covered(&now, |h| c.cover(h)), want) {
            let_go(holds);
            tell(g, "The clothes didn't fit. You keep what you had on.");
            if let Ok(me) = g.player() {
                if me.model().is_ok_and(|m| m == who) {
                    let _ = dress(g, &me, &i_wear, |_, _| ());
                }
            }
            return;
        }
        let before = core::mem::replace(&mut shared.borrow_mut().holds, holds);
        let_go(before);
        let _ = g.store().set(&last_key(who.hash()), logic::to_text(&now));
        let on = clothes_of(&c, &now);
        if decent(&c, &on) {
            let _ = g.store().set(&seen_key(who.hash()), logic::to_text(&on));
        }
        watch(&shared, g, turn, taken);
        kit::changed(g, who.hash(), c.has_tank(&now), DEEP);
        done(g, &c);
    });
    if r.is_err() {
        state.borrow_mut().busy = false;
        let_go(kept);
    }
    r
}

fn take(state: &Shared, g: &Game<'_>) -> Result<()> {
    let (strip, any_body) = {
        let st = state.borrow();
        if st.busy {
            return Ok(());
        }
        (st.strip, st.any_body)
    };
    let Some((them, sex)) = nearest(state, g) else {
        tell(g, "Stand next to a grown person who is down and still has clothes.");
        return Ok(());
    };
    let who = g.player()?.model()?;
    let Some((_, mine)) = clothing::grown(who) else {
        tell(g, "This character can't change clothes.");
        return Ok(());
    };
    if mine != sex && !any_body {
        tell(g, "These clothes are made for another body. You can allow that in the mod menu.");
        return Ok(());
    }
    let Some(c) = Clothing::read() else {
        tell(g, "The game's clothing list can't be read.");
        return Ok(());
    };
    let they_wear = worn(g, &them)?;
    viper::log!("swap: model {:016x} ({mine:?}) takes from {:016x} ({sex:?})", who.hash(), them.model()?.hash());
    list(&c, "they wear", &they_wear);
    let clothes = clothes_of(&c, &they_wear);
    if clothes.is_empty() {
        mark_bare(state, them.handle()?);
        tell(g, "They have no clothes to take.");
        return Ok(());
    }
    let left = if strip { plain(g, &c, sex) } else { None };
    if strip && left.is_none() {
        viper::log!("no plain underwear for them: they keep their clothes");
    }
    let left = left.map(|p| (logic::undressed(&they_wear, &p, |h| c.part(h)), p));
    let victim = them.handle()?;
    let holds = hold(&clothes);
    let packed = clothes.clone();
    let shared = state.clone();
    wear(state, g, c, clothes, holds, false, move |g, c| {
        tell(g, match pack(g, c, who.hash(), &packed) {
            Packed::Full => "Outfit taken, but your bag is full. Remove one in the mod menu.",
            _ => "Outfit taken and put in your bag.",
        });
        if let Some((left, plain)) = left {
            undress(shared, g, victim, left, plain, they_wear);
        }
    })
}

/// Puts on an outfit from the bag, loading it first if the game has dropped it.
fn put_on(state: &Shared, g: &Game<'_>, clothes: Vec<Item>) -> Result<()> {
    if state.borrow().busy {
        return Ok(());
    }
    let me = g.player()?;
    if hindered(g, &me) {
        tell(g, if moving(&me) { "Stop the vehicle to change your outfit." } else { "You can't change clothes right now." });
        return Ok(());
    }
    let who = me.model()?;
    state.borrow_mut().busy = true;
    let holds = hold(&clothes);
    let mut next = 0;
    let shared = state.clone();
    let (words, wanted) = (holds.clone(), clothes.clone());
    // The list is long: it is read only once the sets are in, and then twice a second.
    let there = move |g: &Game<'_>| {
        if g.now_ms() < next || !words.iter().all(|&w| sets::ready(w)) {
            return false;
        }
        next = g.now_ms() + 500;
        Clothing::read().is_some_and(|c| wanted.iter().all(|i| c.has(i.0)))
    };
    g.when(LOAD_MS, there, move |g, loaded| {
        shared.borrow_mut().busy = false;
        let same = g.player().is_ok_and(|me| me.model().is_ok_and(|m| m == who) && !hindered(g, &me));
        let c = Clothing::read().filter(|_| loaded && same);
        let Some(c) = c else {
            viper::log!("outfit not put on: loaded {loaded}, still free to change {same}");
            let_go(holds);
            tell(g, "That outfit can't be put on right now.");
            return Ok(());
        };
        let clothes = with_flippers(g, &c, who, clothes);
        let r = wear(&shared, g, c, clothes, holds, true, move |g, c| {
            name_again(g, c, who.hash());
            tell(g, "Outfit changed.");
        });
        report(g, r)
    });
    Ok(())
}

/// Scuba gear saved without anything on the feet gets its flippers, in the bag too.
fn with_flippers(g: &Game<'_>, c: &Clothing, who: viper::Model, mut clothes: Vec<Item>) -> Vec<Item> {
    let Some(piece) = clothing::grown(who).and_then(|(_, sex)| c.missing_flippers(&clothes, sex)) else { return clothes };
    let slot = bag(g, who.hash()).into_iter().find(|b| logic::same(&b.2, &clothes)).map(|b| b.0);
    clothes.push((piece, USUAL));
    let r = slot.map(|s| g.store().set(&bag_key(who.hash(), s), logic::to_text(&clothes)));
    viper::log!("flippers {piece:08x} added, bag {slot:?}: {r:?}");
    clothes
}

/// Tries to get the flippers on before leaving the feet bare.
const FEET_TRIES: u32 = 3;

/// Looks now and then whether the game left the player half dressed, and dresses them again.
fn stay_dressed(state: &Shared, g: &Game<'_>, before: &mut Vec<Item>, bare: &mut logic::Bare) {
    let free = {
        let st = state.borrow();
        st.keep_on && !st.busy && !st.wheel
    };
    let Ok(me) = g.player() else {
        before.clear();
        return bare.wait();
    };
    if !free || !me.is_alive() || hindered(g, &me) || viper_rt::bus::any_menu_blocking(g.now_ms()) {
        before.clear();
        return bare.wait();
    }
    let (Ok(who), Ok(now)) = (me.model(), worn(g, &me)) else {
        before.clear();
        return bare.wait();
    };
    // The game's list is long: it is read only when there is something to find out.
    let changed = now != *before;
    if !changed && bare.idle() {
        return;
    }
    let Some(c) = Clothing::read() else { return };
    // Of pieces that aren't in the list right now nobody can tell what they are.
    if now.iter().any(|i| !c.has(i.0)) {
        before.clear();
        return bare.wait();
    }
    *before = now.clone();
    // A save made before the flippers were there brings the scuba gear back without them.
    if clothing::grown(who).and_then(|(_, sex)| c.missing_flippers(&now, sex)).is_some() {
        if state.borrow().feet < FEET_TRIES {
            state.borrow_mut().feet += 1;
            viper::log!("scuba gear without flippers: put back on");
            let _ = put_on(state, g, clothes_of(&c, &now));
            return;
        }
    } else {
        state.borrow_mut().feet = 0;
    }
    let dressed = decent(&c, &now);
    if dressed && !mission::on_mission() {
        // What a mission dresses them in isn't theirs.
        let _ = g.store().set(&seen_key(who.hash()), logic::to_text(&clothes_of(&c, &now)));
    }
    if changed && !dressed {
        viper::log!("half dressed: {} pieces, {} of them clothes, mission {}", now.len(), clothes_of(&c, &now).len(), mission::on_mission());
    }
    if !bare.step(g.now_ms(), dressed) {
        return;
    }
    // Without a note yet: the outfit from the bag that was put on last.
    let clothes = stored(g, &seen_key(who.hash())).or_else(|| {
        let last = stored(g, &last_key(who.hash()))?;
        bag(g, who.hash()).into_iter().map(|b| b.2).find(|b| b.iter().all(|i| last.contains(i)))
    });
    let Some(clothes) = clothes else {
        viper::log!("half dressed, but no outfit is known to put back on");
        return;
    };
    viper::log!("putting the last outfit back on: {} pieces", clothes.len());
    let _ = put_on(state, g, clothes);
}

/// Puts what the player wears in the bag.
fn keep(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let Some(c) = Clothing::read() else {
        tell(g, "The game's clothing list can't be read.");
        return Ok(());
    };
    let clothes = clothes_of(&c, &worn(g, &me)?);
    let text = if clothes.is_empty() {
        "You have no clothes on. Get dressed first, then save the outfit."
    } else {
        match pack(g, &c, me.model()?.hash(), &clothes) {
            Packed::Yes => "Outfit saved to your bag.",
            Packed::Already => "That outfit is in your bag already.",
            Packed::Full => "Your bag is full. Remove an outfit first.",
        }
    };
    tell(g, text);
    Ok(())
}

/// Leaves them in underwear, and gives the clothes back if the underwear didn't go on.
fn undress(state: Shared, g: &Game<'_>, victim: ScriptHandle, left: Vec<Item>, plain: Vec<Item>, before: Vec<Item>) {
    let Some(them) = g.ped_from_handle(victim) else { return };
    let r = dress(g, &them, &left, move |g, now| {
        if plain.iter().all(|p| now.iter().any(|n| n.0 == p.0)) {
            viper::log!("they are in their underwear");
            mark_bare(&state, victim);
            return;
        }
        viper::log!("the underwear didn't go on: they get their clothes back");
        if let Some(them) = g.ped_from_handle(victim) {
            let _ = dress(g, &them, &before, |_, _| ());
        }
    });
    if let Err(e) = r {
        viper::log!("they keep their clothes: {e}");
    }
}

/// Notes when borrowed clothes disappear: the game may drop them once nobody near wears them.
fn watch(state: &Shared, g: &Game<'_>, turn: u32, taken: Vec<u32>) {
    let state = state.clone();
    let mut last = usize::MAX;
    let mut n = 0;
    g.every(CHECK_MS, move |g| {
        n += 1;
        if state.borrow().turn != turn || n > CHECKS {
            viper::log!("clothes watched {n} times, {last} pieces on at the end");
            return Ok(Flow::Stop);
        }
        let Ok(now) = g.player().and_then(|me| worn(g, &me)) else { return Ok(Flow::Continue) };
        let on = taken.iter().filter(|h| now.iter().any(|w| w.0 == **h)).count();
        if on != last {
            viper::log!("after {} s: {on} of {} taken pieces on", u64::from(n) * CHECK_MS / 1000, taken.len());
            last = on;
        }
        Ok(Flow::Continue)
    });
}

fn change_back(state: &Shared, g: &Game<'_>) -> Result<()> {
    if state.borrow().busy {
        return Ok(());
    }
    let me = g.player()?;
    let who = me.model()?.hash();
    let Some(own) = stored(g, &own_key(who)) else {
        tell(g, "Nothing to change back: you haven't put on an outfit from the bag.");
        return Ok(());
    };
    if me.position()?.z < DEEP {
        let wearing = worn(g, &me)?;
        if Clothing::read().is_some_and(|c| c.has_tank(&wearing) && !c.has_tank(&own)) {
            tell(g, "You need your air tank down here.");
            return Ok(());
        }
    }
    {
        let mut st = state.borrow_mut();
        st.busy = true;
        st.turn += 1;
    }
    let shared = state.clone();
    let want = own.clone();
    let r = dress(g, &me, &own, move |g, now| {
        shared.borrow_mut().busy = false;
        if logic::same(&now, &want) {
            let _ = g.store().set(&own_key(who), "");
            let _ = g.store().set(&last_key(who), "");
            let before = core::mem::take(&mut shared.borrow_mut().holds);
            let_go(before);
            if let Some(c) = Clothing::read() {
                kit::changed(g, who, c.has_tank(&now), DEEP);
            }
            tell(g, "You are back in what you wore before.");
        } else {
            tell(g, "Not everything came back. Try again, or change at a wardrobe.");
        }
    });
    if r.is_err() {
        state.borrow_mut().busy = false;
    }
    r
}

/// What can be flicked to: the bag without the outfit that is on, then the player's own clothes.
fn choices(g: &Game<'_>) -> Result<Vec<(String, Option<Vec<Item>>)>> {
    let me = g.player()?;
    let who = me.model()?.hash();
    let on = Clothing::read().and_then(|c| worn(g, &me).ok().map(|w| clothes_of(&c, &w))).unwrap_or_default();
    let mut list: Vec<_> =
        bag(g, who).into_iter().filter(|b| !logic::same(&b.2, &on)).map(|(_, name, clothes)| (name, Some(clothes))).collect();
    if stored(g, &own_key(who)).is_some() {
        list.push((String::from("My Own Clothes"), None));
    }
    Ok(list)
}

/// Goes to the next or the previous outfit while the wheel is open.
fn flick(state: &Shared, forward: bool) {
    let mut st = state.borrow_mut();
    if !st.wheel || !st.hanger || !st.quick || st.busy {
        return;
    }
    let f = &mut st.flick;
    let Some(list) = f.list.as_deref() else { return };
    f.at = logic::flick(f.at, list.len(), forward);
    viper::log!("flick: {}", f.at.and_then(|a| list.get(a)).map_or("no change", |o| &o.0));
}

/// Draws the outfits next to the open wheel.
fn show_list(state: &Shared, g: &Game<'_>, by_pad: bool) {
    let mut st = state.borrow_mut();
    let st = &mut *st;
    let Some(outfits) = &st.flick.list else { return };
    let len = outfits.len() + 1;
    let at = st.flick.at.map_or(0, |a| a + 1);
    let first = logic::first_row(at, len, list::ROWS);
    let names = core::iter::once("Current Outfit\t\t1").chain(outfits.iter().map(|o| o.0.as_str()));
    let rows: Vec<&str> = names.skip(first).take(list::ROWS).collect();
    let view = list::View {
        counter: format!("{} / {len}", at + 1),
        rows: rows.join("\n"),
        highlighted: at - first,
        hint: if by_pad {
            "D-pad up / down: choose.  Let go of the wheel to wear it.  Y: outfit bag"
        } else {
            "Arrow up / down: choose.  Let go of the wheel to wear it.  O: outfit bag"
        },
    };
    if st.list.failed() {
        // The names alone, then.
        let name = st.flick.at.and_then(|a| outfits.get(a)).map_or("Current Outfit", |o| &o.0);
        let text = format!("{name} ({}). {}", view.counter, view.hint);
        if st.told != text {
            let _ = g.clear_help_text();
            let _ = g.help_text(&text, 60_000);
            st.told = text;
        }
        return;
    }
    st.list.show(g, view);
}

/// Opens the menu at the bag, instead of the list.
fn open_bag(state: &Shared, g: &Game<'_>) {
    {
        let mut st = state.borrow_mut();
        if !st.wheel || !st.hanger || st.busy {
            return;
        }
        st.from_wheel = true;
        st.flick = Flick::default();
        st.list.hide(g);
    }
    g.open_menu();
}

/// The wheel closed: puts on what was flicked to.
fn choose(state: &Shared, g: &Game<'_>) -> Result<()> {
    let f = core::mem::take(&mut state.borrow_mut().flick);
    let Some((name, clothes)) = f.at.and_then(|a| f.list?.into_iter().nth(a)) else { return Ok(()) };
    viper::log!("chosen on the wheel: {name}");
    match clothes {
        Some(clothes) => put_on(state, g, clothes),
        None => change_back(state, g),
    }
}

struct SwapMenu {
    state: Shared,
    /// The outfits on the open page.
    shown: Vec<(usize, String, Vec<Item>)>,
}

const PAGE_MAIN: u32 = 0;
const PAGE_BAG: u32 = 1;
const PAGE_REMOVE: u32 = 2;
const PAGE_RENAME: u32 = 3;

const ROW_KEEP: usize = 0;
const ROW_BAG: usize = 1;
const ROW_TAKE: usize = 2;
const ROW_BACK: usize = 3;
const ROW_REMOVE: usize = 4;
const ROW_RENAME: usize = 5;
const ROW_STRIP: usize = 6;
const ROW_ANY: usize = 7;
const ROW_QUICK: usize = 8;
const ROW_KEEP_ON: usize = 9;

fn save_row() -> Row {
    Row::action("Save Current Outfit").description("Adds what you have on now to the bag. Doesn't change your clothes.")
}

impl SwapMenu {
    fn rows(&self) -> Vec<Row> {
        let st = self.state.borrow();
        alloc::vec![
            save_row(),
            Row::submenu("Outfit Bag").description("Change into an outfit you took or saved."),
            Row::action("Take Outfit").description("Stand next to someone who is down, then choose this."),
            Row::action("Change Back").description("Puts on what you wore before you used the bag. Do this before you save the game."),
            Row::submenu("Remove an Outfit").description("Takes an outfit out of the bag for good."),
            Row::submenu("Rename an Outfit").description("Give an outfit in the bag your own name."),
            Row::toggle("Leave Them in Underwear", st.strip).description("Off: they keep a copy of their clothes."),
            Row::toggle("Clothes for Another Body", st.any_body)
                .description("Also take women's clothes as Jason and men's as Lucia. They may look broken."),
            Row::toggle("Quick Outfits on Wheel", st.quick)
                .description("Lists your outfits when the hanger is highlighted on the wheel. D-pad up or down chooses, letting go changes."),
            Row::toggle("Keep Me Dressed", st.keep_on)
                .description("Puts your last outfit back on when a mission or a load leaves you without trousers."),
        ]
    }

    fn look(&mut self, g: &Game<'_>) -> Result<()> {
        self.shown = bag(g, g.player()?.model()?.hash());
        Ok(())
    }

    fn outfits(&self) -> impl Iterator<Item = Row> + '_ {
        self.shown.iter().map(|b| Row::action(b.1.clone()).detail(format!("{}", b.0 + 1)))
    }

    /// The outfits first, then the row that saves another.
    fn bag_rows(&mut self, g: &Game<'_>) -> Result<Vec<Row>> {
        let me = g.player()?;
        let c = Clothing::read();
        if let Some(c) = &c {
            name_again(g, c, me.model()?.hash());
        }
        self.look(g)?;
        let on = c.and_then(|c| worn(g, &me).ok().map(|w| clothes_of(&c, &w))).unwrap_or_default();
        let mut rows: Vec<Row> = self
            .shown
            .iter()
            .map(|(_, name, clothes)| {
                let row = Row::action(name.clone()).description("Change into this outfit.");
                if logic::same(clothes, &on) { row.detail("Wearing") } else { row }
            })
            .collect();
        rows.push(save_row().detail(format!("{} of {BAG}", self.shown.len())));
        Ok(rows)
    }

    fn bag_page(&mut self, g: &Game<'_>) -> Result<Page> {
        Ok(Page::new(PAGE_BAG, "Outfit Bag", self.bag_rows(g)?))
    }

    fn remove_page(&mut self, g: &Game<'_>) -> Result<Page> {
        self.look(g)?;
        let mut rows: Vec<Row> = self.outfits().map(|r| r.description("Removes it for good.")).collect();
        if rows.is_empty() {
            rows.push(Row::action("Your bag is empty"));
        }
        Ok(Page::new(PAGE_REMOVE, "Remove an Outfit", rows))
    }

    fn rename_page(&mut self, g: &Game<'_>) -> Result<Page> {
        self.look(g)?;
        let mut rows: Vec<Row> = self.outfits().map(|r| r.description("Type a new name.")).collect();
        if rows.is_empty() {
            rows.push(Row::action("Your bag is empty"));
        }
        Ok(Page::new(PAGE_RENAME, "Rename an Outfit", rows))
    }
}

impl MenuHandler for SwapMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        if core::mem::take(&mut self.state.borrow_mut().from_wheel) {
            return self.bag_page(g);
        }
        Ok(Page::new(PAGE_MAIN, "Outfit Swap", self.rows()))
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        let r = match event {
            Event::Selected { page: PAGE_MAIN, row: ROW_BAG } => {
                let page = self.bag_page(g)?;
                menu.push(page);
                return Ok(());
            }
            Event::Selected { page: PAGE_MAIN, row: ROW_REMOVE } => {
                let page = self.remove_page(g)?;
                menu.push(page);
                return Ok(());
            }
            Event::Selected { page: PAGE_MAIN, row: ROW_RENAME } => {
                let page = self.rename_page(g)?;
                menu.push(page);
                return Ok(());
            }
            Event::Selected { page: PAGE_RENAME, row } => {
                menu.close();
                return match self.shown.get(row) {
                    Some((slot, name, _)) => rename(g, g.player()?.model()?.hash(), *slot, name),
                    None => Ok(()),
                };
            }
            Event::Selected { page: PAGE_REMOVE, row } => {
                if let Some((slot, name, _)) = self.shown.get(row) {
                    let who = g.player()?.model()?.hash();
                    g.store().set(&bag_key(who, *slot), "")?;
                    tell(g, &format!("Removed: {name}"));
                }
                menu.close();
                return Ok(());
            }
            Event::Selected { page: PAGE_MAIN, row: ROW_TAKE } => take(&self.state, g),
            Event::Selected { page: PAGE_MAIN, row: ROW_BACK } => {
                change_back(&self.state, g)
            }
            Event::Selected { page, row }
                if (page == PAGE_MAIN && row == ROW_KEEP) || (page == PAGE_BAG && row == self.shown.len()) =>
            {
                // The menu stays open, and the bag shows the outfit at once.
                report(g, keep(g))?;
                if page == PAGE_BAG {
                    let rows = self.bag_rows(g)?;
                    if let Some(page) = menu.page_mut() {
                        page.set_rows(rows);
                    }
                }
                return Ok(());
            }
            Event::Selected { page: PAGE_BAG, row } => match self.shown.get(row) {
                Some(b) => put_on(&self.state, g, b.2.clone()),
                None => return Ok(()),
            },
            Event::Toggled { row, on, .. } => {
                let key = match row {
                    ROW_STRIP => {
                        self.state.borrow_mut().strip = on;
                        "strip"
                    }
                    ROW_ANY => {
                        self.state.borrow_mut().any_body = on;
                        "any_body"
                    }
                    ROW_QUICK => {
                        self.state.borrow_mut().quick = on;
                        "quick"
                    }
                    ROW_KEEP_ON => {
                        self.state.borrow_mut().keep_on = on;
                        "keep_on"
                    }
                    _ => return Ok(()),
                };
                return g.store().set(key, on);
            }
            _ => return Ok(()),
        };
        menu.close();
        report(g, r)
    }
}

/// The controller, also while Windows doesn't say that the game has the focus: then only what the game
/// itself reads tells that it is played, and Windows is asked for the triggers, which it leaves out.
fn game_pad(now: u64) -> pad::PadState {
    let mut out = pad::read_game_pad(now);
    let Some(own) = pad::read_game_devices() else { return out };
    out.connected = true;
    out.buttons |= own.buttons;
    if win32::focused_window().is_none() {
        for s in (0..4).filter_map(win32::xinput_get_state) {
            out.left_trigger = out.left_trigger.max(s.gamepad.left_trigger);
            out.right_trigger = out.right_trigger.max(s.gamepad.right_trigger);
        }
    }
    out
}

/// Whether the player holds the wheel open. The game's control doesn't always read as held while it
/// is, so the controller's own button counts too.
fn wheel_open(g: &Game<'_>) -> bool {
    WHEEL.iter().any(|&c| controls::pressed(g, c) || controls::raw_value(g, c) > 0.5) || game_pad(g.now_ms()).buttons & pad::BTN_LB != 0
}

fn report(g: &Game<'_>, r: Result<()>) -> Result<()> {
    if let Err(e) = r {
        tell(g, &format!("The clothes can't be changed: {e}"));
    }
    Ok(())
}

fn register(m: &mut Mod) {
    m.description("Swap into the clothes of someone who is down.");
    let state: Shared = Rc::new(RefCell::new(State { strip: true, any_body: false, busy: false, turn: 0, feet: 0, holds: Vec::new(), from_wheel: false, quick: true, keep_on: true, wheel: false, hanger: false, flick: Flick::default(), list: list::List::default(), told: String::new(), bare: Vec::new() }));
    m.mod_menu(SwapMenu { state: state.clone(), shown: Vec::new() });
    let st = state.clone();
    m.button_prompt(ButtonPrompt::new(PROMPT, PadButton::Right, Key::E), move |g| {
        let r = take(&st, g);
        report(g, r)
    });
    // The controller's buttons are read while the wheel is open.
    for (name, key, forward) in [("previous_outfit", Key::Up, false), ("next_outfit", Key::Down, true)] {
        let st = state.clone();
        m.action(name, key, move |_| {
            flick(&st, forward);
            Ok(())
        });
    }
    let st = state.clone();
    m.action("outfit_bag", Key::O, move |g| {
        open_bag(&st, g);
        Ok(())
    });
    let st = state.clone();
    m.on_unload(move |_| {
        let words = core::mem::take(&mut st.borrow_mut().holds);
        let_go(words);
        wheel::stop();
        Ok(())
    });
    let st = state.clone();
    m.unbound_action("change_back", move |g| {
        let r = change_back(&st, g);
        report(g, r)
    });
    m.on_start(move |g| {
        {
            let mut st = state.borrow_mut();
            st.strip = g.store().get_bool("strip").unwrap_or(true);
            st.any_body = g.store().get_bool("any_body").unwrap_or(false);
            st.quick = g.store().get_bool("quick").unwrap_or(true);
            st.keep_on = g.store().get_bool("keep_on").unwrap_or(true);
        }
        viper::log!("clothing list readable: {}", Clothing::read().is_some());
        let mut since = None;
        let mut buttons = 0;
        let mut hold = false;
        let (mut label, mut tried) = (wheel::Wheel::default(), false);
        let st = state.clone();
        g.every(WHEEL_EVERY_MS, move |g| {
            let now = g.now_ms();
            let state = game_pad(now);
            let pad = state.buttons;
            // Still held when the wheel closes, it doesn't take the phone out.
            hold &= pad & (pad::BTN_DPAD_UP | pad::BTN_DPAD_DOWN) != 0;
            if hold {
                controls::disable(g, controls::PHONE);
            }
            let pressed = pad & !core::mem::replace(&mut buttons, pad);
            if !wheel_open(g) || (viper_rt::bus::any_menu_blocking(now) && !st.borrow().wheel) {
                since = None;
                tried = false;
                // Looked for in time, once the player is in the game.
                if g.player().is_ok() {
                    label.prepare(now);
                }
                if core::mem::take(&mut st.borrow_mut().wheel) {
                    st.borrow_mut().hanger = false;
                    {
                        let mut st = st.borrow_mut();
                        st.list.hide(g);
                        if !core::mem::take(&mut st.told).is_empty() {
                            let _ = g.clear_help_text();
                        }
                    }
                    let r = choose(&st, g);
                    report(g, r)?;
                }
                return Ok(Flow::Continue);
            }
            if now.saturating_sub(*since.get_or_insert(now)) < WHEEL_MS {
                return Ok(Flow::Continue);
            }
            if !core::mem::replace(&mut st.borrow_mut().wheel, true) {
                st.borrow_mut().flick = Flick::default();
            }
            // Outfits belong to the hanger. Leaving it takes back what was chosen.
            let hanger = label.on_hanger(now);
            if core::mem::replace(&mut st.borrow_mut().hanger, hanger) && !hanger {
                let mut st = st.borrow_mut();
                st.flick.at = None;
                st.list.hide(g);
                if !core::mem::take(&mut st.told).is_empty() {
                    let _ = g.clear_help_text();
                }
            }
            if !hanger {
                return Ok(Flow::Continue);
            }
            // Once it stops, the list comes.
            if !tried && g.player().is_ok_and(|me| moving(&me)) {
                let mut st = st.borrow_mut();
                let text = "Stop the vehicle to change your outfit.";
                if st.told != text {
                    let _ = g.help_text(text, 60_000);
                    st.told = String::from(text);
                }
                return Ok(Flow::Continue);
            }
            if !core::mem::replace(&mut tried, true) {
                if !core::mem::take(&mut st.borrow_mut().told).is_empty() {
                    let _ = g.clear_help_text();
                }
                if g.player().is_ok_and(|me| !hindered(g, &me)) {
                    let list = choices(g);
                    viper::log!("on the hanger: {:?} outfits, read in {} ms", list.as_ref().map(Vec::len), viper_rt::sys::now_ms().saturating_sub(now));
                    let mut st = st.borrow_mut();
                    if st.quick && !st.busy {
                        st.flick.list = list.ok();
                    }
                } else {
                    let me = g.player();
                    viper::log!(
                        "on the hanger, but no outfits now: cutscene {}, down {:?}, on foot {:?}",
                        g.cutscene_active(),
                        me.as_ref().map(|me| is_down(me)),
                        me.as_ref().map(|me| matches!(me.vehicle(), Ok(None)))
                    );
                }
            }
            if st.borrow().flick.list.is_none() {
                return Ok(Flow::Continue);
            }
            if pressed & pad::BTN_Y != 0 {
                open_bag(&st, g);
                return Ok(Flow::Continue);
            }
            // That button also gets into a car.
            controls::disable(g, controls::ENTER);
            controls::disable(g, controls::Control::named("INPUT_VEH_EXIT"));
            // D-pad up also takes the phone out.
            controls::disable(g, controls::PHONE);
            for (button, forward) in [(pad::BTN_DPAD_UP, false), (pad::BTN_DPAD_DOWN, true)] {
                if pressed & button != 0 {
                    hold = true;
                    flick(&st, forward);
                }
            }
            show_list(&st, g, pad & pad::BTN_LB != 0);
            Ok(Flow::Continue)
        });
        let st = state.clone();
        let (mut before, mut bare) = (Vec::new(), logic::Bare::default());
        g.every(DRESSED_EVERY_MS, move |g| {
            stay_dressed(&st, g, &mut before, &mut bare);
            Ok(Flow::Continue)
        });
        let state = state.clone();
        let mut shown = None;
        g.every(LOOK_EVERY_MS, move |g| {
            // The wheel uses the same button.
            let free = !state.borrow().busy && !state.borrow().wheel;
            if free && nearest(&state, g).is_some() {
                let r = g.offer_prompt(PROMPT, "Take outfit");
                if shown.as_ref() != Some(&r) {
                    viper::log!("prompt: {r:?}");
                    shown = Some(r);
                }
            } else {
                shown = None;
            }
            Ok(Flow::Continue)
        });
        Ok(())
    });
}

