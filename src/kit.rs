//! What goes with scuba gear and isn't clothing: the harpoon gun and the metal detector. They come
//! with the outfit, and those that did go again with it. The player's own stay.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use viper::{Game, Weapon};

use crate::{logic, mission};

/// The game's harpoon gun and hand-held metal detector (`weapon_tool_detector`), and the rounds each
/// comes with.
const KIT: [(u32, u32, &str); 2] = [(0x9C77_67FE, 20, "harpoon gun"), (0xD17E_2826, 0, "metal detector")];
/// Given, a weapon is in the inventory and in the hand after this long.
const GIVEN_MS: u64 = 2_500;

fn lent_key(who: u64) -> String {
    format!("lent_{who:x}")
}

fn lent(g: &Game<'_>, who: u64) -> Vec<u32> {
    logic::hashes(&g.store().get(&lent_key(who)).unwrap_or_default())
}

fn remember(g: &Game<'_>, who: u64, lent: &[u32]) {
    let _ = g.store().set(&lent_key(who), &logic::hashes_text(lent));
}

/// The player changed into an outfit with (`diving`) or without an air tank.
pub fn changed(g: &Game<'_>, who: u64, diving: bool, deep: f32) {
    if diving { bring(g, who, deep) } else { take_back(g, who) }
}

fn bring(g: &Game<'_>, who: u64, deep: f32) {
    let Ok(me) = g.player() else { return };
    let missing: Vec<_> = KIT.iter().filter(|k| me.has_weapon(Weapon::from_hash(k.0)) == Ok(false)).copied().collect();
    let mut all = lent(g, who);
    for &(hash, rounds, name) in &missing {
        let r = me.give_weapon(Weapon::from_hash(hash), rounds);
        viper::log!("scuba kit: {name}: {r:?}");
        if r.is_ok() && !all.contains(&hash) {
            all.push(hash);
        }
    }
    remember(g, who, &all);
    if missing.is_empty() {
        viper::log!("scuba kit: all there");
        return;
    }
    g.sequence("scuba_kit")
        .wait(GIVEN_MS)
        .then(move |g| {
            let me = g.player()?;
            let absent: Vec<&str> = missing.iter().filter(|k| me.has_weapon(Weapon::from_hash(k.0)) != Ok(true)).map(|k| k.2).collect();
            viper::log!("scuba kit: not there {absent:?}");
            if !absent.is_empty() {
                g.notify(&format!("No room for the {}.", absent.join(" and the ")))?;
            }
            // On land nobody needs to see a harpoon gun.
            let held = me.weapon_in_hand()?.map(|w| w.hash());
            if me.position()?.z > deep && missing.iter().any(|k| held == Some(k.0)) {
                me.holster_weapon()?;
            }
            Ok(())
        })
        .start();
}

fn take_back(g: &Game<'_>, who: u64) {
    let all = lent(g, who);
    // A mission may need them.
    if all.is_empty() || mission::on_mission() {
        return;
    }
    let Ok(me) = g.player() else { return };
    let stay: Vec<u32> = all
        .into_iter()
        .filter(|&h| {
            let w = Weapon::from_hash(h);
            let r = if me.has_weapon(w) == Ok(true) { me.remove_weapon(w) } else { Ok(()) };
            viper::log!("scuba kit: {h:08x} goes: {r:?}");
            r.is_err()
        })
        .collect();
    remember(g, who, &stay);
}
