//! Keeps people's clothes loaded. The game knows most pieces only while someone near wears a set
//! that has them; asking for that set brings them back and keeps them. The calls and the list of
//! which set has which piece (`npc_cache.bin`) are from VIper's appearance menu.

use alloc::vec::Vec;

use viper::Model;
use viper_rt::engine;
use viper_rt::layout::game as cmd;
use viper_rt::link::game_addr;

use crate::clothing::code_is;

/// `(Key* out, u32 model id, u32 set)`: the key a set is asked for by.
const KEY_OF: (u32, [u8; 16]) =
    (0x0075_E940, [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xff, 0x44]);
/// The model request, which takes a set's key.
const REQUEST: (u32, [u8; 16]) =
    (0x007A_0F90, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38]);

static LIST: &[u8] = include_bytes!("npc_cache.bin");

/// A set's key, as the game keeps it (12 bytes).
#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Key([u32; 4]);

/// Asks the game for a set; keep the request until [`stop`]. `None` if the game refuses.
pub fn start((model, set): (u64, u32)) -> Option<u16> {
    #[repr(C, align(16))]
    struct Zero([u8; 16]);
    type Request = extern "C" fn(*mut u16, *const u32, *const Key, *const u32, u8, u8, u8, *const Zero);
    if !code_is(&KEY_OF) || !code_is(&REQUEST) {
        return None;
    }
    let id = engine::lookup_model(Model::from_hash(model).hash())?.id;
    let mut key = Key::default();
    // SAFETY: the function's first bytes were checked; it fills 12 bytes of our own block.
    let key_of: extern "C" fn(*mut Key, u32, u32) -> usize = unsafe { core::mem::transmute(game_addr(KEY_OF.0)) };
    key_of(&mut key, id, set);
    if key.0[0] == 0 {
        return None;
    }
    // SAFETY: checked as above; the call is the one VIper makes for a model, with a key.
    let request: Request = unsafe { core::mem::transmute(game_addr(REQUEST.0)) };
    let (mut word, zero, extra) = (0u16, 0u32, Zero([0; 16]));
    // The last flag asks for the clothes too.
    request(&mut word, &id, &key, &zero, cmd::model_request::FLAGS_SCRIPT, 1, 1, &extra);
    (word & cmd::model_request::INDEX_MASK != 0).then_some(word)
}

pub fn ready(word: u16) -> bool {
    engine::model_request_loaded(word)
}

pub fn stop(word: u16) {
    engine::release_model_request(word);
}

/// The sets (model, set) that have these pieces, each once. Pieces in no set are left out: the
/// player's own wardrobe is always there.
pub fn having(pieces: &[u32]) -> Vec<(u64, u32)> {
    search(LIST, pieces).unwrap_or_default()
}

/// `None` if the list is cut short.
fn search(list: &[u8], wanted: &[u32]) -> Option<Vec<(u64, u32)>> {
    struct Bytes<'a>(&'a [u8]);
    impl Bytes<'_> {
        fn skip(&mut self, n: usize) -> Option<()> {
            self.0 = self.0.get(n..)?;
            Some(())
        }
        fn take(&mut self, n: usize) -> Option<u64> {
            let v = self.0.get(..n)?.iter().rev().fold(0, |v, &x| v << 8 | u64::from(x));
            self.skip(n)?;
            Some(v)
        }
        fn num(&mut self, n: usize) -> Option<usize> {
            self.take(n).map(|v| v as usize)
        }
    }
    let mut b = Bytes(list.strip_prefix(b"NPC2")?);
    let (sources, kinds, styles, looks, pieces) = (b.num(4)?, b.num(4)?, b.num(4)?, b.num(4)?, b.num(4)?);
    let width = b.num(4)?;
    let mut from = Vec::new();
    for _ in 0..sources {
        from.push((b.take(8)?, b.take(4)? as u32));
    }
    b.skip(4 * (kinds + styles + looks))?;
    let mut out = Vec::new();
    for _ in 0..pieces {
        let hash = b.take(4)? as u32;
        let source = b.num(2)?;
        b.skip(3)?; // kind, body
        let n = b.num(2)?;
        b.skip(n * width)?;
        let n = b.num(1)?;
        b.skip(2 * n)?;
        if wanted.contains(&hash) {
            let s = *from.get(source)?;
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    b.0.is_empty().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_to_its_end() {
        assert_eq!(search(LIST, &[]), Some(Vec::new()));
        assert_eq!(search(&LIST[..LIST.len() - 1], &[]), None);
        assert_eq!(search(b"no", &[]), None);
    }

    #[test]
    fn pieces_lead_to_sets() {
        // The first piece: after the header, 2081 sources of 12 bytes and the three tables.
        let at = 28 + 2081 * 12 + 4 * (0x1e7 + 0x2a1 + 0x125);
        let first = u32::from_le_bytes(LIST[at..at + 4].try_into().unwrap());
        assert_eq!(having(&[first]).len(), 1);
        assert_eq!(having(&[first, first]).len(), 1);
        assert!(having(&[1]).is_empty());
    }
}
