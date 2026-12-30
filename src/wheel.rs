//! Whether the clothes hanger is highlighted on the game's own wheel. The wheel writes the kind of
//! the highlighted thing in its middle ("Outfits" for the hanger), and the label keeps the number
//! of that text, the same in every language. Where the label lies differs each time the game
//! starts, so a thread looks for it. All reads go through Windows, which refuses a bad address
//! instead of crashing, and nothing is written.

use alloc::vec;
use alloc::vec::Vec;
use core::ffi::c_void;
use core::mem::size_of;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use viper_rt::{hooks, sys, win32};

/// The class of a label's text, and from there: the label's own number, and the text's.
const LABEL_CLASS: usize = 0x061A_2ED0;
const LABEL_ID: usize = 0x24;
const TEXT_ID: usize = 0x40;
const KIND: u32 = 0x8606_E983;
const OUTFITS: u32 = 0x00E1_C0A1;
/// The game's own memory, where the label was found.
const FROM: usize = 0x1_0000_0000;
const TO: usize = 0x1_8000_0000;
const STEP: usize = 1 << 20;
/// How long to wait before looking again: longer each time.
const AGAIN_MS: u64 = 5_000;
const LONGEST_MS: u64 = 80_000;

/// The wheel has two of them, with the same text.
static FOUND: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
static LOOKING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

type ReadMemory = unsafe extern "system" fn(*mut c_void, *const c_void, *mut c_void, usize, *mut usize) -> i32;
type Query = unsafe extern "system" fn(*const c_void, *mut Region, usize) -> usize;

/// `MEMORY_BASIC_INFORMATION`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Region {
    base: usize,
    whole: usize,
    whole_protect: u32,
    partition: u32,
    size: usize,
    state: u32,
    protect: u32,
    kind: u32,
    pad: u32,
}

/// Fills `out` from `at`; `false` if that can't be read.
fn read_into(at: usize, out: &mut [u8]) -> bool {
    // SAFETY: only looks up a function of a library every process has.
    let Some(f) = (unsafe { win32::resolve_proc("kernel32.dll", "ReadProcessMemory") }) else { return false };
    let mut n = 0;
    // SAFETY: the documented signature; -1 is this process, and the buffer has that many bytes.
    unsafe {
        let f: ReadMemory = core::mem::transmute(f);
        f(usize::MAX as *mut c_void, at as *const c_void, out.as_mut_ptr().cast(), out.len(), &mut n) != 0 && n == out.len()
    }
}

fn read<const N: usize>(at: usize) -> Option<[u8; N]> {
    let mut b = [0; N];
    read_into(at, &mut b).then_some(b)
}

fn word(at: usize) -> Option<usize> {
    read(at).map(usize::from_le_bytes)
}

fn number(at: usize) -> Option<u32> {
    read(at).map(u32::from_le_bytes)
}

fn is_label(at: usize, class: usize) -> bool {
    word(at) == Some(class) && number(at - LABEL_ID) == Some(KIND)
}

/// Looks through the game's memory from `from` to `to`.
fn search(from: usize, to: usize, class: usize) -> Vec<usize> {
    const COMMITTED: u32 = 0x1000;
    const PRIVATE: u32 = 0x20000;
    const READ_WRITE: u32 = 0x04;
    const READ_WRITE_RUN: u32 = 0x40;
    const GUARD: u32 = 0x100;
    let mut found = Vec::new();
    // SAFETY: only looks up a function of a library every process has.
    let Some(proc) = (unsafe { win32::resolve_proc("kernel32.dll", "VirtualQuery") }) else { return found };
    // SAFETY: the documented signature.
    let query: Query = unsafe { core::mem::transmute(proc) };
    let mut part: Vec<u8> = vec![0; STEP];
    // The copy being looked through can hold a copy of the label.
    let own = part.as_ptr() as usize..part.as_ptr() as usize + STEP;
    let mut at = from;
    while at < to {
        let mut r = Region::default();
        // SAFETY: the struct is the one Windows fills, with its size.
        if unsafe { query(at as *const c_void, &mut r, size_of::<Region>()) } == 0 || r.size == 0 {
            break;
        }
        let end = r.base.saturating_add(r.size);
        let plain = r.protect & (READ_WRITE | READ_WRITE_RUN) != 0 && r.protect & GUARD == 0;
        while r.state == COMMITTED && r.kind == PRIVATE && plain && at < end.min(to) {
            if STOP.load(Ordering::Acquire) {
                return Vec::new();
            }
            let len = (end.min(to) - at).min(STEP);
            if read_into(at, &mut part[..len]) {
                let words = part[..len].chunks_exact(8).enumerate();
                for (i, _) in words.filter(|(_, w)| **w == class.to_le_bytes()) {
                    if !own.contains(&(at + 8 * i)) && is_label(at + 8 * i, class) {
                        found.push(at + 8 * i);
                    }
                }
            }
            at += len;
        }
        at = end;
    }
    found
}

unsafe extern "system" fn look(_: *mut c_void) -> u32 {
    let since = sys::now_ms();
    let found = search(FROM, TO, hooks::game_base() + LABEL_CLASS);
    viper::log!("the wheel's label: found {}, after {} ms", found.len(), sys::now_ms().saturating_sub(since));
    for (i, f) in FOUND.iter().enumerate() {
        f.store(found.get(i).copied().unwrap_or(0), Ordering::Release);
    }
    LOOKING.store(false, Ordering::Release);
    0
}

#[derive(Default)]
pub struct Wheel {
    next: u64,
    wait: u64,
    seen: Option<u32>,
    logged: u32,
}

impl Wheel {
    /// The number of the text in the middle of the wheel. It stays when the wheel closes.
    fn kind(&mut self, now: u64) -> Option<u32> {
        let base = hooks::game_base();
        if base == 0 || LOOKING.load(Ordering::Acquire) {
            return None;
        }
        let labels = FOUND.iter().map(|f| f.load(Ordering::Acquire));
        let kind = labels.filter(|&a| a != 0 && is_label(a, base + LABEL_CLASS)).find_map(|a| number(a + TEXT_ID));
        if kind.is_none() && now >= self.next && !LOOKING.swap(true, Ordering::AcqRel) {
            self.wait = (self.wait * 2).clamp(AGAIN_MS, LONGEST_MS);
            self.next = now + self.wait;
            // SAFETY: `look` needs no argument, and `stop` waits for it before the mod goes.
            if !unsafe { sys::spawn_thread(look, core::ptr::null_mut()) } {
                LOOKING.store(false, Ordering::Release);
            }
        }
        if kind.is_some() {
            self.wait = 0;
        }
        kind
    }

    /// Whether the hanger is highlighted. Call it while the wheel is open.
    pub fn on_hanger(&mut self, now: u64) -> bool {
        let kind = self.kind(now);
        if kind != self.seen {
            self.seen = kind;
            if self.logged < 80 {
                self.logged += 1;
                viper::log!("wheel: highlighted {kind:x?}, hanger {}", kind == Some(OUTFITS));
            }
        }
        kind == Some(OUTFITS)
    }

    /// Has the label looked for before it is needed.
    pub fn prepare(&mut self, now: u64) {
        self.kind(now);
    }
}

/// Ends the search and waits for it, before the mod is unloaded.
pub fn stop() {
    STOP.store(true, Ordering::Release);
    for _ in 0..100 {
        if !LOOKING.load(Ordering::Acquire) {
            // Let its last few instructions go by before the mod may be unloaded.
            sys::sleep_ms(20);
            break;
        }
        sys::sleep_ms(10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_is_known_by_its_class_and_number() {
        const CLASS: usize = 0x7FF6_5432_0000;
        let mut o = vec![0u64; 32];
        let at = o.as_ptr() as usize + 0x80;
        o[16] = CLASS as u64;
        o[(0x80 - LABEL_ID) / 8] = u64::from(KIND) << 32;
        o[16 + TEXT_ID / 8] = u64::from(OUTFITS);
        assert_eq!((0x80 - LABEL_ID) % 8, 4);
        assert!(is_label(at, CLASS) && !is_label(at, CLASS + 8));
        assert_eq!(number(at + TEXT_ID), Some(OUTFITS));
        assert_eq!(search(at & !0xFFF, at + 0x40, CLASS), [at]);
        o[(0x80 - LABEL_ID) / 8] = 0;
        assert!(!is_label(at, CLASS), "another label");
        assert_eq!(search(at & !0xFFF, at + 0x40, CLASS), []);
        assert_eq!(word(8), None);
    }
}
