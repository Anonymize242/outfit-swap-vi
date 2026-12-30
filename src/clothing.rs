//! Reads the game's clothing tables and what a model's record says about its body. Nothing is written,
//! the code that uses each table is compared first, and every address is checked before it is read.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use viper::Model;
use viper_rt::engine::rd;
use viper_rt::link::game_addr;
use viper_rt::sys;

use crate::logic::{self, Part, Sex};

const PIECES: u32 = 0x0AB5_66C0;
const KINDS: u32 = 0x0AB5_67F8;
/// Instructions that load the tables, which prove their addresses.
const SITES: [(u32, [u8; 7]); 3] = [
    (0x011D_6061, [0x0f, 0xb7, 0x15, 0x98, 0x07, 0x98, 0x09]),
    (0x011D_606D, [0x4c, 0x8b, 0x05, 0x84, 0x07, 0x98, 0x09]),
    (0x041A_8CA2, [0x48, 0x8b, 0x0d, 0x67, 0x60, 0x85, 0x05]),
];
const KIND_SIZE: usize = 40;
const KIND_KEPT: usize = 0x20;
const PIECE_SIZE: usize = 0x58;
const PARENT: usize = 0x04;
/// A piece's properties (24 bytes each: key, value count, values), and the one that says its style.
const PROPS: usize = 0x30;
const PROP_COUNT: usize = 0x38;
const STYLE: u32 = 0xA947_3AB4;
const PIECE_KIND: usize = 0x18;
const GROUP_SIZE: usize = 0xD0;

/// `Archetype* (u64 model, u32* id, u8 0)`, and its first bytes.
const ARCHETYPE: (u32, [u8; 16]) =
    (0x000B_F810, [0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xc9, 0x74, 0x4b, 0x44, 0x8b, 0x15, 0xb4, 0x64, 0x61, 0x07]);
const MODEL_RIG: usize = 0x128;
const MODEL_FLAGS: usize = 0x296;

#[derive(Default)]
struct Mem {
    lo: usize,
    hi: usize,
}

impl Mem {
    fn ok(&mut self, at: usize, len: usize) -> bool {
        if !(0x1_0000..0x7FFF_FFFE_0000).contains(&at) {
            return false;
        }
        let end = at + len;
        let mut p = at;
        while p < end {
            if !(self.lo..self.hi).contains(&p) {
                match sys::query(p) {
                    Some(r) if r.readable() => (self.lo, self.hi) = (r.base, r.base + r.size),
                    _ => return false,
                }
            }
            if self.hi <= p {
                return false;
            }
            p = self.hi;
        }
        true
    }

    fn get<T: Copy>(&mut self, at: usize) -> Option<T> {
        // SAFETY: the range was just checked to be committed and readable.
        self.ok(at, core::mem::size_of::<T>()).then(|| unsafe { rd(at) })
    }
}

/// Whether the game's code at an address is what it should be.
pub fn code_is(f: &(u32, [u8; 16])) -> bool {
    Mem::default().get::<[u8; 16]>(game_addr(f.0)) == Some(f.1)
}

/// The skeleton and sex of a surely grown person's model.
pub fn grown(model: Model) -> Option<(u32, Sex)> {
    let mut m = Mem::default();
    if !code_is(&ARCHETYPE) {
        return None;
    }
    let mut id = 0u32;
    // SAFETY: the function's first bytes were checked; it only looks the hash up.
    let f: extern "C" fn(u64, *mut u32, u8) -> usize = unsafe { core::mem::transmute(game_addr(ARCHETYPE.0)) };
    let at = f(model.hash(), &mut id, 0);
    if at == 0 {
        return None;
    }
    let rig = m.get::<u32>(at + MODEL_RIG)?;
    Some((rig, logic::grown(rig, m.get::<u8>(at + MODEL_FLAGS)?)?))
}

/// The pieces the game knows right now (it adds and drops some as people come and go).
pub struct Clothing {
    kept: BTreeMap<u32, bool>,
    pieces: BTreeMap<u32, usize>,
}

impl Clothing {
    pub fn read() -> Option<Clothing> {
        let mut m = Mem::default();
        if SITES.iter().any(|(at, code)| m.get::<[u8; 7]>(game_addr(*at)) != Some(*code)) {
            return None;
        }
        let list: usize = m.get(game_addr(KINDS))?;
        let n = m.get::<u16>(game_addr(KINDS) + 8)? as usize;
        if n == 0 || n > 0x4000 {
            return None;
        }
        let mut kept = BTreeMap::new();
        for i in 0..n {
            let at = list + i * KIND_SIZE;
            kept.insert(m.get::<u32>(at)?, m.get::<u8>(at + KIND_KEPT)? != 0);
        }
        let t: usize = m.get(game_addr(PIECES))?;
        let records: usize = m.get(t + 0x10)?;
        let n = (m.get::<u32>(t + 0x18)? & 0x0FFF_FFFF) as usize;
        let groups: usize = m.get(t + 0x20)?;
        if !n.is_power_of_two() || n > 0x1_0000 {
            return None;
        }
        let mut pieces = BTreeMap::new();
        for g in 0..n {
            let group: [u8; GROUP_SIZE] = m.get(groups + g * GROUP_SIZE)?;
            for i in 0..16 {
                if group[i] >= 0x80 {
                    continue;
                }
                let word = |o: usize| u32::from_le_bytes([group[o], group[o + 1], group[o + 2], group[o + 3]]);
                let (hash, index) = (word(0x10 + 12 * i), word(0x14 + 12 * i) as usize);
                if index < n * 16 {
                    pieces.insert(hash, records + index * PIECE_SIZE);
                }
            }
        }
        (!pieces.is_empty()).then_some(Clothing { kept, pieces })
    }

    pub fn has(&self, piece: u32) -> bool {
        self.record(&mut Mem::default(), piece).is_some()
    }

    fn record(&self, m: &mut Mem, piece: u32) -> Option<usize> {
        let at = *self.pieces.get(&piece)?;
        (m.get::<u32>(at) == Some(piece)).then_some(at)
    }

    /// The piece's kind: its own, or the one it inherits.
    pub fn kind(&self, piece: u32) -> u32 {
        let mut m = Mem::default();
        let mut hash = piece;
        for _ in 0..8 {
            let Some(at) = self.record(&mut m, hash) else { break };
            match m.get::<u32>(at + PIECE_KIND) {
                Some(k) if k != 0 => return k,
                _ => {}
            }
            hash = m.get::<u32>(at + PARENT).unwrap_or(0);
        }
        0
    }

    /// The game's styles for the piece (swim, denim, dress...): its own, or those it inherits.
    pub fn styles(&self, piece: u32) -> Vec<u32> {
        let mut m = Mem::default();
        let mut hash = piece;
        for _ in 0..8 {
            let Some(at) = self.record(&mut m, hash) else { break };
            let props = m.get::<usize>(at + PROPS).unwrap_or(0);
            let n = m.get::<u16>(at + PROP_COUNT).unwrap_or(0) as usize;
            for q in (0..if n <= 64 { n } else { 0 }).map(|i| props + i * 24) {
                if m.get::<u32>(q) != Some(STYLE) {
                    continue;
                }
                let count = m.get::<u32>(q + 12).unwrap_or(0).min(12) as usize;
                let values = m.get::<usize>(q + 16).unwrap_or(0);
                return (0..count).map_while(|i| m.get::<u32>(values + 4 * i)).collect();
            }
            hash = m.get::<u32>(at + PARENT).unwrap_or(0);
        }
        Vec::new()
    }

    /// What clothes are called: the name now, and what the first versions called them.
    pub fn title(&self, clothes: &[(u32, u32)]) -> (String, String) {
        let pieces: Vec<(u32, Vec<u32>)> = clothes.iter().map(|i| (self.kind(i.0), self.styles(i.0))).collect();
        (logic::title(&pieces), logic::old_title(&pieces.iter().map(|p| p.0).collect::<Vec<_>>()))
    }

    pub fn has_tank(&self, items: &[(u32, u32)]) -> bool {
        items.iter().any(|i| logic::is_tank(self.kind(i.0), &self.styles(i.0)))
    }

    /// The flippers missing from scuba gear, if the game has them.
    pub fn missing_flippers(&self, items: &[(u32, u32)], sex: Sex) -> Option<u32> {
        let pieces: Vec<(u32, Vec<u32>)> = items.iter().map(|i| (self.kind(i.0), self.styles(i.0))).collect();
        let piece = logic::FLIPPERS[usize::from(matches!(sex, Sex::Woman))];
        (logic::needs_flippers(&pieces) && self.has(piece)).then_some(piece)
    }

    pub fn cover(&self, piece: u32) -> (bool, bool) {
        logic::cover(self.kind(piece))
    }

    pub fn part(&self, piece: u32) -> Part {
        let k = self.kind(piece);
        if logic::is_dive_gear(k, &self.styles(piece)) {
            return Part::Clothes;
        }
        logic::part(k, self.kept.get(&k).copied())
    }
}
