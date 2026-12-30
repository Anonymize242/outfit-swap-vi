//! Whether a story mission runs, as Drop Pin Saves finds it out.

use alloc::vec::Vec;

use viper_rt::layout::game::{self as layout, script_thread as st};
use viper_rt::{engine, link};

const MISSION_MODULE: u32 = 0xB63F_E7D7;

/// Whether a story mission runs.
pub fn on_mission() -> bool {
    let ok = |p: usize| (0x10000..0x0000_8000_0000_0000).contains(&p) && p & 7 == 0;
    let mut open: Vec<usize> = Vec::new();
    // SAFETY: the way VIper walks the same tables: every pointer is checked before use.
    unsafe {
        let n = engine::rd::<u16>(link::game_addr(layout::SCRIPT_THREAD_COUNT)) as usize;
        let table = engine::rd::<usize>(link::game_addr(layout::SCRIPT_THREADS));
        if !ok(table) {
            return false;
        }
        for i in 0..n.min(1024) {
            let t = engine::rd::<usize>(table + 8 * i);
            if !ok(t) || engine::rd::<u32>(t + st::ID) == 0 || !st::STATE_LIVE.contains(&engine::rd::<u8>(t + st::STATE)) {
                continue;
            }
            let p = engine::rd::<usize>(t + st::PROGRAM);
            if ok(p) && !open.contains(&p) {
                open.push(p);
            }
        }
        let mut i = 0;
        while i < open.len() && open.len() < 400 {
            let p = open[i];
            i += 1;
            if engine::rd::<u32>(p + st::PROGRAM_HASH) == MISSION_MODULE {
                return true;
            }
            let count = engine::rd::<u32>(p + st::PROGRAM_IMPORT_COUNT) as usize;
            let imports = engine::rd::<usize>(p + st::PROGRAM_IMPORTS);
            if count > 1000 || !ok(imports) {
                continue;
            }
            for k in 0..count {
                let m = engine::rd::<usize>(imports + st::PROGRAM_IMPORT_STRIDE * k);
                if ok(m) && !open.contains(&m) {
                    open.push(m);
                }
            }
        }
    }
    false
}
