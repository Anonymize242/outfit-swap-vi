//! Which clothes change hands. Knows nothing of the game, so it can be tested.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// A piece of clothing and its variant.
pub type Item = (u32, u32);

/// What a piece is to the swap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Changes hands.
    Clothes,
    /// Stays with whoever wears it.
    Underwear,
    /// Hair, skin, piercings, bags and holsters, and whatever isn't known: never touched.
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sex {
    Man,
    Woman,
}

/// Skeletons of grown people (the last two are Lucia's and Jason's). Children and animals have others.
const MEN: [u32; 2] = [0xB0EC_E884, 0xB8BD_4666];
const WOMEN: [u32; 2] = [0x3AB4_ABB3, 0xDF83_B9AF];
pub const LEADS: [u32; 2] = [0xDF83_B9AF, 0xB8BD_4666];

/// The sex of a surely grown person; `None` for everyone and everything else. `flags`: the model's,
/// whose lowest bit marks children.
pub fn grown(rig: u32, flags: u8) -> Option<Sex> {
    if flags & 1 != 0 {
        None
    } else if MEN.contains(&rig) {
        Some(Sex::Man)
    } else if WOMEN.contains(&rig) {
        Some(Sex::Woman)
    } else {
        None
    }
}

const UNDERWEAR: [u32; 4] = [0x768B_C00A, 0xA997_270C, 0xB26E_035D, 0x7B42_0F92]; // undies, bras, lingerie, socks

/// Covers the upper body.
#[rustfmt::skip]
const UPPER: [u32; 9] = [
    0xB717_4333, // tshirts
    0xC2F6_269A, // tshirt
    0x1B3E_549C, // shirts
    0xB82D_0DBA, // jackets
    0x70D4_BE6A, // hoodies
    0x690F_FEE0, // sweatshirts
    0x3F50_F104, // tanktops
    0x96B7_9275, // bodice
    0x9088_52AF, // bodysuit
];

/// Covers the lower body.
#[rustfmt::skip]
const LOWER: [u32; 3] = [
    0x1D4C_528A, // pants
    0x9173_11A8, // shorts
    0xA0E3_AB7F, // skirts
];

/// Covers both.
#[rustfmt::skip]
const FULL: [u32; 3] = [
    0xAC82_AD6B, // fullbody
    0xE067_789F, // dress
    0x596D_BAB8, // costume
];

/// Other clothing, which can't be relied on to cover anything.
#[rustfmt::skip]
const OTHER: [u32; 34] = [
    0x119F_1244, // helmets
    0x192E_2C0B, // braceletleft
    0x1FA3_2872, // swimsuit
    0x2385_8DCE, // armorarm
    0x284F_1925, // necklaces
    0x2BBA_24D3, // beltbuckles
    0x3459_6CE1, // basetops
    0x3F7F_3587, // badges
    0x485E_E834, // vests
    0x4E34_7DC1, // basebottoms
    0x5FC2_9285, // neckwear
    0x6283_5DE4, // armorloadout
    0x7505_EF42, // masks
    0x76F0_E272, // aprons
    0x777E_C6EF, // boots
    0x7939_AA29, // rings
    0x7A4C_DFC3, // goggles
    0x7FE8_4E9E, // watches
    0x8E88_BCDE, // armorleg
    0x93D8_D754, // towel
    0x9925_C067, // hats
    0xAA76_2282, // specs
    0xAC64_1C9A, // gilets
    0xB8F8_D0AE, // bandanas
    0xBCC9_A791, // headphones
    0xBF71_8B3A, // wraps
    0xC612_EE21, // anklets
    0xCB93_90D3, // beltattachments
    0xD26C_92CC, // cape
    0xD49A_5421, // shades
    0xD7C6_BADD, // shoes
    0xE42F_A6F7, // bracelets
    0xEABE_0032, // gloves
    0xF8BB_65BE, // armortorso
];

const BACKPACKS: u32 = 0xA0D2_7180;
const LIGHTS: u32 = 0xA478_703E;
const TANK: u32 = 0x0404_4647;

/// An air tank, which the game files under backpacks.
pub fn is_tank(kind: u32, styles: &[u32]) -> bool {
    kind == BACKPACKS && styles.contains(&TANK)
}

/// The flippers of the game's leads, for a man and a woman.
pub const FLIPPERS: [u32; 2] = [0xF8B8_A182, 0x6A13_47BD];
const FOOTWEAR: [u32; 2] = [0x777E_C6EF, 0xD7C6_BADD];

/// Whether an outfit is scuba gear with nothing for the feet. `pieces`: kind and styles of each.
pub fn needs_flippers(pieces: &[(u32, Vec<u32>)]) -> bool {
    pieces.iter().any(|p| is_tank(p.0, &p.1)) && !pieces.iter().any(|p| FOOTWEAR.contains(&p.0))
}

/// Numbers as the store keeps them.
pub fn hashes_text(all: &[u32]) -> String {
    all.iter().map(|h| format!("{h:x}")).collect::<Vec<_>>().join(" ")
}

pub fn hashes(text: &str) -> Vec<u32> {
    text.split_whitespace().filter_map(|w| u32::from_str_radix(w, 16).ok()).collect()
}

/// Scuba gear that isn't filed under clothes: the tank and the dive light. The game keeps both on
/// through a change of clothes; here they belong to the outfit.
pub fn is_dive_gear(kind: u32, styles: &[u32]) -> bool {
    kind == LIGHTS || is_tank(kind, styles)
}

/// Only kinds known to be clothing change hands: the game's list also has blood, dirt, tan lines and
/// shop dummies. `kept`: whether the game keeps the kind on through every change of clothes.
pub fn part(kind: u32, kept: Option<bool>) -> Part {
    if UNDERWEAR.contains(&kind) {
        Part::Underwear
    } else if kept == Some(false) && [&UPPER[..], &LOWER, &FULL, &OTHER].iter().any(|l| l.contains(&kind)) {
        Part::Clothes
    } else {
        Part::Own
    }
}

/// What the first versions called an outfit: only its kinds of pieces.
pub fn old_title(kinds: &[u32]) -> String {
    const NAMES: [(u32, &str); 15] = [
        (0xAC82_AD6B, "Overalls"),
        (0xE067_789F, "Dress"),
        (0x596D_BAB8, "Costume"),
        (0xB82D_0DBA, "Jacket"),
        (0x70D4_BE6A, "Hoodie"),
        (0x690F_FEE0, "Sweatshirt"),
        (0x1B3E_549C, "Shirt"),
        (0xB717_4333, "T-Shirt"),
        (0xC2F6_269A, "T-Shirt"),
        (0x3F50_F104, "Tank Top"),
        (0x1D4C_528A, "Pants"),
        (0x9173_11A8, "Shorts"),
        (0xA0E3_AB7F, "Skirt"),
        (0x119F_1244, "Helmet"),
        (0x9925_C067, "Hat"),
    ];
    let mut out: Vec<&str> = Vec::new();
    for (k, n) in NAMES {
        if kinds.contains(&k) && !out.contains(&n) && out.len() < 3 {
            out.push(n);
        }
    }
    if out.is_empty() {
        out.push("Clothes");
    }
    out.join(", ")
}

/// Whether a kind covers the upper and the lower body.
pub fn cover(kind: u32) -> (bool, bool) {
    let full = FULL.contains(&kind);
    (full || UPPER.contains(&kind), full || LOWER.contains(&kind))
}

/// What a set of pieces covers.
pub fn covered(items: &[Item], cover: impl Fn(u32) -> (bool, bool)) -> (bool, bool) {
    items.iter().map(|i| cover(i.0)).fold((false, false), |a, c| (a.0 || c.0, a.1 || c.1))
}

/// Worn instead of trousers, though it covers less.
const SWIM: [u32; 3] = [0x1FA3_2872, 0x4E34_7DC1, 0x93D8_D754];

/// Whether someone has at least something on over their underwear below the waist.
pub fn decent(kinds: &[u32]) -> bool {
    kinds.iter().any(|&k| cover(k).1 || SWIM.contains(&k))
}

/// Watches whether the player is left without trousers, as the game does after some missions and
/// loads. Says when to dress them again.
#[derive(Default)]
pub struct Bare {
    since: Option<u64>,
    tries: u32,
}

impl Bare {
    pub fn step(&mut self, now: u64, decent: bool) -> bool {
        if decent {
            *self = Self::default();
            return false;
        }
        let since = *self.since.get_or_insert(now);
        // Trying clothes on is over by then. Each try waits longer.
        if self.tries >= 3 || now.saturating_sub(since) < 12_000 * (1 + u64::from(self.tries)) {
            return false;
        }
        self.since = Some(now);
        self.tries += 1;
        true
    }

    /// Nothing more comes of it until the clothes change.
    pub fn idle(&self) -> bool {
        self.tries >= 3 || (self.since.is_none() && self.tries == 0)
    }

    /// Something else is going on: the time starts again.
    pub fn wait(&mut self) {
        self.since = None;
    }
}

/// Whether `now` covers all that `want` does.
pub fn as_covered(now: (bool, bool), want: (bool, bool)) -> bool {
    (now.0 || !want.0) && (now.1 || !want.1)
}

/// Whether the player's own clothes should be remembered. `last`: what the last swap left them in.
/// No while any of that is still on, or when nothing is, as after the game dropped it.
pub fn is_own(wearing: &[Item], last: Option<&[Item]>, part: impl Fn(u32) -> Part) -> bool {
    let Some(last) = last else { return true };
    let mut clothes = wearing.iter().filter(|i| part(i.0) == Part::Clothes).peekable();
    clothes.peek().is_some() && !clothes.any(|i| last.contains(i))
}

/// The wearer's own body and underwear with the other's clothes; `None` if there are none to take.
/// Own clothes stay on where the other's cover less. `bare_top`: no top is part of the outfit, so an
/// own one comes off.
pub fn dressed_as(
    mine: &[Item],
    theirs: &[Item],
    bare_top: bool,
    part: impl Fn(u32) -> Part,
    cover: impl Fn(u32) -> (bool, bool),
) -> Option<Vec<Item>> {
    let taken: Vec<Item> = theirs.iter().copied().filter(|i| part(i.0) == Part::Clothes).collect();
    if taken.is_empty() {
        return None;
    }
    let new = covered(&taken, &cover);
    let new = (new.0 || bare_top, new.1);
    let stays = |h: u32| part(h) != Part::Clothes || !as_covered(new, cover(h));
    let mut out: Vec<Item> = mine.iter().copied().filter(|i| stays(i.0)).collect();
    for i in taken {
        if !out.iter().any(|o| o.0 == i.0) {
            out.push(i);
        }
    }
    Some(out)
}

/// What is left on someone whose clothes were taken. `plain`: underwear for them, for the body above
/// and below; it replaces what they had under their clothes.
pub fn undressed(theirs: &[Item], plain: &[Item], part: impl Fn(u32) -> Part) -> Vec<Item> {
    let mut out: Vec<Item> = theirs.iter().copied().filter(|i| part(i.0) == Part::Own).collect();
    out.extend_from_slice(plain);
    out
}

/// Names for a kind of clothing: by style, and the last one for any other style.
type Names = &'static [(u32, &'static str)];

/// Main pieces, from the outermost in: the first an outfit has names it. Styles are the game's.
#[rustfmt::skip]
const TOPS: &[(&[u32], Names)] = &[
    (&[0xAC82_AD6B], &[(0xAEC9_18CC, "Boiler Suit"), (0x81D8_F780, "Romper"), (0x0F64_5CFC, "Wetsuit"), (0xA90A_E93C, "Overalls"), (0, "Bodysuit")]),
    (&[0x596D_BAB8], &[(0, "Costume")]),
    (&[0xE067_789F], &[
        (0x1289_C7C8, "Mini Dress"), (0x47AE_791A, "Sun Dress"), (0xF333_7BE1, "Cocktail Dress"), (0xD01F_630C, "Wrap Dress"),
        (0xABAC_C4F3, "Tunic"), (0x0338_5330, "Jumpsuit"), (0xA6EB_4BE6, "Hospital Gown"), (0xAEC9_18CC, "Boiler Suit"), (0, "Dress"),
    ]),
    (&[0xB82D_0DBA], &[
        (0x2DE5_D8C9, "Denim Jacket"), (0x3435_5B73, "Track Jacket"), (0xAC41_B8DE, "Suit Jacket"), (0x5BB2_6C38, "Bomber Jacket"),
        (0x8125_BCF9, "Blazer"), (0xE4A7_2C17, "Biker Jacket"), (0xE745_C170, "Cardigan"), (0x4EE5_2D63, "Baseball Jacket"),
        (0x8A5F_B3DF, "Harrington Jacket"), (0x20F7_21D7, "Work Jacket"), (0x1590_2C82, "Racer Jacket"), (0x61B1_6101, "Robe"),
        (0x3C78_7F90, "Fur Coat"), (0x8C87_2D19, "Shacket"), (0xD933_ADCF, "Field Jacket"), (0xE88E_8BFE, "Coach Jacket"), (0, "Jacket"),
    ]),
    (&[0x70D4_BE6A], &[(0x9599_1859, "Zip Hoodie"), (0, "Hoodie")]),
    (&[0x690F_FEE0], &[(0, "Sweatshirt")]),
    (&[0x1B3E_549C], &[
        (0xF4E1_CC96, "Casual Shirt"), (0xE067_789F, "Dress Shirt"), (0x663E_177E, "Cuban Shirt"), (0x9B0F_15AA, "Military Shirt"),
        (0x4C8C_A955, "Military Shirt"), (0xAF36_2052, "Cropped Shirt"), (0x118C_7BE0, "Cropped Shirt"), (0x7D63_F67F, "Blouse"), (0, "Shirt"),
    ]),
    (&[0xB717_4333, 0xC2F6_269A], &[
        (0x4310_2087, "Polo Shirt"), (0xAF36_2052, "Crop Top"), (0x18C3_233D, "Sports T-Shirt"), (0x3513_91B1, "Sports T-Shirt"),
        (0x5FCC_2AA1, "Henley Shirt"), (0x2BE2_670E, "V-Neck T-Shirt"), (0x9F69_C251, "Raglan T-Shirt"), (0, "T-Shirt"),
    ]),
    (&[0x3F50_F104], &[(0x118C_7BE0, "Crop Top"), (0x18C3_233D, "Sports Top"), (0x3513_91B1, "Sports Top"), (0, "Tank Top")]),
    (&[0x1FA3_2872], &[(0, "Swimsuit")]),
];
#[rustfmt::skip]
const BOTTOMS: &[(&[u32], Names)] = &[
    (&[0x1D4C_528A], &[
        (0x86B4_D1A0, "Jeans"), (0xF225_A922, "Cargo Trousers"), (0x3435_5B73, "Track Pants"), (0xE067_789F, "Suit Trousers"),
        (0xF408_B0AA, "Leggings"), (0x1B8A_A396, "Chinos"), (0x9B0F_15AA, "Military Trousers"), (0x190E_F6B5, "Work Trousers"),
        (0x118C_7BE0, "Cropped Trousers"), (0x9A4B_6C78, "Scrubs"), (0, "Trousers"),
    ]),
    (&[0x9173_11A8], &[
        (0x04AD_48D2, "Swim Shorts"), (0x5DA2_A411, "Swim Shorts"), (0x3C14_D035, "Board Shorts"), (0x86B4_D1A0, "Denim Shorts"),
        (0x18C3_233D, "Sports Shorts"), (0x3513_91B1, "Sports Shorts"), (0xF225_A922, "Cargo Shorts"), (0x1B8A_A396, "Chino Shorts"),
        (0x3435_5B73, "Track Shorts"), (0xF4E1_CC96, "Casual Shorts"), (0x9B0F_15AA, "Military Shorts"), (0x190E_F6B5, "Work Shorts"),
        (0x52BE_F9DF, "Hot Pants"), (0, "Shorts"),
    ]),
    (&[0xA0E3_AB7F], &[(0xC5CA_D72C, "Pencil Skirt"), (0xA96E_1F1C, "Tube Skirt"), (0, "Skirt")]),
];

fn piece_name(lists: &[(&[u32], Names)], pieces: &[(u32, Vec<u32>)]) -> Option<&'static str> {
    lists.iter().find_map(|(kinds, names)| {
        let (_, styles) = pieces.iter().find(|p| kinds.contains(&p.0))?;
        names.iter().find(|n| n.0 == 0 || styles.contains(&n.0)).map(|n| n.1)
    })
}

/// What an outfit is called, like "Military Shirt & Jeans". `pieces`: kind and styles of each.
pub fn title(pieces: &[(u32, Vec<u32>)]) -> String {
    if pieces.iter().any(|p| is_tank(p.0, &p.1)) {
        return "Scuba Gear".into();
    }
    match (piece_name(TOPS, pieces), piece_name(BOTTOMS, pieces)) {
        (Some(top), Some(bottom)) => format!("{top} & {bottom}"),
        (Some(one), None) | (None, Some(one)) => one.into(),
        (None, None) => old_title(&pieces.iter().map(|p| p.0).collect::<Vec<_>>()),
    }
}

/// The name, with a number if another outfit has it.
pub fn unused(name: String, taken: &[String]) -> String {
    if !taken.contains(&name) {
        return name;
    }
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken.contains(n)).unwrap_or(name)
}

pub fn to_text(items: &[Item]) -> String {
    items.iter().map(|i| format!("{:x}:{:x} ", i.0, i.1)).collect()
}

pub fn from_text(s: &str) -> Option<Vec<Item>> {
    s.split_whitespace()
        .map(|w| {
            let (a, b) = w.split_once(':')?;
            Some((u32::from_str_radix(a, 16).ok()?, u32::from_str_radix(b, 16).ok()?))
        })
        .collect()
}

/// The next choice in a row of `len`, forward or back. `None`: keep what is worn; it comes between
/// the last and the first.
pub fn flick(at: Option<usize>, len: usize, forward: bool) -> Option<usize> {
    let n = len + 1;
    let now = at.filter(|&a| a < len).map_or(0, |a| a + 1);
    ((now + if forward { 1 } else { n - 1 }) % n).checked_sub(1)
}

/// The first of `room` rows to show, so that row `at` of `len` is among them, in the middle if it can be.
pub fn first_row(at: usize, len: usize, room: usize) -> usize {
    at.saturating_sub(room / 2).min(len.saturating_sub(room))
}

/// The same pieces, in any order.
pub fn same(a: &[Item], b: &[Item]) -> bool {
    let sorted = |x: &[Item]| {
        let mut v = x.to_vec();
        v.sort_unstable();
        v
    };
    sorted(a) == sorted(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIRT: u32 = 0xB717_4333;
    const PANTS: u32 = 0x1D4C_528A;
    const HAT: u32 = 0x9925_C067;
    const DRESS: u32 = 0xE067_789F;
    const HAIR: u32 = 0x864B_03AE;
    const LEGS: u32 = 0x4492_5BFD;

    /// Pieces 1x are shirts, 2x trousers, 3x underwear, 4x hair, 5x body, 6x hats, 7x dresses.
    fn p(h: u32) -> Part {
        match h >> 4 {
            1 => part(SHIRT, Some(false)),
            2 => part(PANTS, Some(false)),
            3 => part(0x768B_C00A, Some(false)),
            4 => part(HAIR, Some(false)),
            5 => part(LEGS, Some(true)),
            6 => part(HAT, Some(false)),
            7 => part(DRESS, Some(false)),
            _ => part(0, None),
        }
    }

    fn c(h: u32) -> (bool, bool) {
        cover(match h >> 4 {
            1 => SHIRT,
            2 => PANTS,
            7 => DRESS,
            _ => 0,
        })
    }

    #[test]
    fn left_without_trousers_they_are_dressed_again() {
        assert!(decent(&[SHIRT, PANTS]) && decent(&[DRESS]) && decent(&[SWIM[0]]));
        assert!(!decent(&[SHIRT, HAT, 0x2385_8DCE, 0xCB93_90D3]), "arm pads and a belt");
        let mut b = Bare::default();
        assert!(!b.step(0, false) && !b.step(11_000, false) && b.step(12_000, false));
        assert!(!b.step(30_000, false) && b.step(36_000, false));
        assert!(b.step(72_000, false) && !b.step(900_000, false), "three tries");
        assert!(b.idle() && Bare::default().idle());
        assert!(!b.step(901_000, true) && !b.step(902_000, false));
        b.wait();
        assert!(!b.step(920_000, false) && b.step(932_000, false));
    }

    #[test]
    fn only_grown_people() {
        assert_eq!(grown(0xB0EC_E884, 0), Some(Sex::Man));
        assert_eq!(grown(0x3AB4_ABB3, 2), Some(Sex::Woman));
        assert_eq!(grown(0xB0EC_E884, 1), None, "a child with a grown skeleton");
        assert_eq!(grown(0x1234_5678, 0), None, "a child's or an animal's skeleton");
        assert_eq!(grown(0, 0), None);
    }

    #[test]
    fn clothes_change_hands_and_bodies_do_not() {
        let mine = [(0x11, 1), (0x21, 1), (0x31, 1), (0x41, 1), (0x51, 1), (0x91, 1)];
        let theirs = [(0x12, 7), (0x22, 8), (0x32, 1), (0x42, 1), (0x52, 1), (0x92, 1)];
        let me = dressed_as(&mine, &theirs, false, p, c).unwrap();
        assert!(same(&me, &[(0x12, 7), (0x22, 8), (0x31, 1), (0x41, 1), (0x51, 1), (0x91, 1)]));
        let left = undressed(&theirs, &[(0x33, 0)], p);
        assert!(same(&left, &[(0x33, 0), (0x42, 1), (0x52, 1), (0x92, 1)]), "one set of underwear, no clothes");
    }

    #[test]
    fn nothing_to_take_changes_nothing() {
        assert_eq!(dressed_as(&[(0x11, 1)], &[(0x32, 1), (0x52, 1)], false, p, c), None);
    }

    #[test]
    fn nobody_loses_their_trousers_to_a_hat() {
        let mine = [(0x11, 1), (0x21, 1), (0x61, 1)];
        assert!(same(&dressed_as(&mine, &[(0x62, 1)], false, p, c).unwrap(), &[(0x11, 1), (0x21, 1), (0x62, 1)]));
        assert!(same(&dressed_as(&mine, &[(0x22, 1)], false, p, c).unwrap(), &[(0x11, 1), (0x22, 1)]));
        assert!(same(&dressed_as(&mine, &[(0x71, 1)], false, p, c).unwrap(), &[(0x71, 1)]));
        assert!(same(&dressed_as(&[(0x71, 1)], &[(0x22, 1)], false, p, c).unwrap(), &[(0x71, 1), (0x22, 1)]));
        assert!(!as_covered((true, false), (true, true)));
        assert!(as_covered((true, true), (true, false)));
    }

    #[test]
    fn a_saved_outfit_without_a_top_goes_on_without_one() {
        // Shorts and a dive vest, put on over a shirt and trousers: the game drops a shirt under the vest.
        let mine = [(0x11, 1), (0x21, 1), (0x51, 1)];
        let kit = [(0x22, 1), (0x62, 1)];
        assert!(same(&dressed_as(&mine, &kit, true, p, c).unwrap(), &[(0x51, 1), (0x22, 1), (0x62, 1)]));
        assert!(same(&dressed_as(&mine, &[(0x62, 1)], true, p, c).unwrap(), &[(0x21, 1), (0x51, 1), (0x62, 1)]), "the trousers stay");
    }

    #[test]
    fn own_clothes_are_not_forgotten() {
        let last = [(0x12, 1), (0x22, 1), (0x51, 1)];
        assert!(is_own(&[(0x11, 1), (0x51, 1)], None, p));
        assert!(!is_own(&last, Some(&last), p));
        assert!(!is_own(&[(0x22, 1), (0x51, 1)], Some(&last), p), "the game dropped the shirt");
        assert!(!is_own(&[(0x51, 1)], Some(&last), p), "the game dropped everything");
        assert!(is_own(&[(0x11, 1), (0x51, 1)], Some(&last), p), "changed at a wardrobe since");
    }

    #[test]
    fn body_parts_and_unknown_kinds_are_never_clothes() {
        // Hair, legs, dirt, a holster, a backpack, an unnamed kind.
        for k in [HAIR, LEGS, 0x83CC_4207, 0xE193_801E, 0xA0D2_7180, 0x96BE_6628] {
            assert_eq!(part(k, Some(false)), Part::Own);
        }
        assert_eq!(part(SHIRT, Some(true)), Part::Own);
        assert_eq!(part(0xDEAD, None), Part::Own);
    }

    #[test]
    fn scuba_gear_is_one_outfit() {
        assert!(is_dive_gear(BACKPACKS, &[TANK]) && is_dive_gear(LIGHTS, &[]));
        assert!(!is_dive_gear(BACKPACKS, &[0x1234]), "a bag or a sling stays on");
        assert!(!is_dive_gear(HAIR, &[TANK]));
        // What the player wore on the boat.
        let shorts = (0x9173_11A8, vec![0x3C14_D035]);
        let kit = [shorts.clone(), (0x7505_EF42, vec![0x7F6C_A80C]), (LIGHTS, vec![]), (BACKPACKS, vec![TANK])];
        assert_eq!(title(&kit), "Scuba Gear");
        assert!(needs_flippers(&kit) && !needs_flippers(&kit[..3]), "only with a tank");
        let mut shod = kit.to_vec();
        shod.push((0xD7C6_BADD, vec![1]));
        assert!(!needs_flippers(&shod));
        assert_eq!(hashes(&hashes_text(&[0x9C77_67FE, 0xD])), [0x9C77_67FE, 0xD]);
        assert!(hashes("").is_empty());
        assert_eq!(title(&[shorts]), "Board Shorts");
    }

    #[test]
    fn outfits_have_names() {
        assert_eq!(old_title(&[PANTS, SHIRT, HAT, HAIR]), "T-Shirt, Pants, Hat");
        // The two outfits of the first test in the game, with the styles it gives their pieces.
        let military = [(PANTS, vec![0x86B4_D1A0]), (0x1B3E_549C, vec![0x4C8C_A955]), (HAT, vec![1]), (0xD7C6_BADD, vec![2])];
        assert_eq!(title(&military), "Military Shirt & Jeans");
        let beach = [(SHIRT, vec![0x623C_2D9C]), (0x9173_11A8, vec![0x04AD_48D2])];
        assert_eq!(title(&beach), "T-Shirt & Swim Shorts");
        assert_eq!(title(&[(PANTS, vec![])]), "Trousers");
        assert_eq!(title(&[(DRESS, vec![7])]), "Dress");
        assert_eq!(title(&[(HAIR, vec![])]), "Clothes");
        let taken = ["Dress".to_string(), "Dress 2".to_string()];
        assert_eq!(unused("Dress".into(), &taken), "Dress 3");
        assert_eq!(unused("Jeans".into(), &taken), "Jeans");
    }

    #[test]
    fn flicking_goes_round_and_can_keep_the_clothes() {
        assert_eq!(flick(None, 3, true), Some(0));
        assert_eq!(flick(Some(0), 3, true), Some(1));
        assert_eq!(flick(Some(2), 3, true), None);
        assert_eq!(flick(None, 3, false), Some(2));
        assert_eq!(flick(Some(0), 3, false), None);
        assert_eq!(flick(None, 0, true), None);
        assert_eq!(flick(None, 0, false), None);
        assert_eq!(flick(Some(7), 3, true), Some(0), "the row got shorter");
    }

    #[test]
    fn the_chosen_row_is_always_on_screen() {
        for len in 1..16 {
            for at in 0..len {
                let first = first_row(at, len, 9);
                assert!((first..first + 9).contains(&at), "{at} of {len}");
                assert!(first == 0 || first + 9 <= len, "no empty rows");
            }
        }
        assert_eq!(first_row(0, 0, 9), 0);
    }

    #[test]
    fn a_look_survives_being_stored() {
        let look = vec![(0xB717_4333, 0x44E2_1C90), (5, 0)];
        assert_eq!(from_text(&to_text(&look)), Some(look));
        assert_eq!(from_text("x:1"), None);
    }
}
