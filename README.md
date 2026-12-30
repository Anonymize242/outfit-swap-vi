# Outfit Swap VI

## Take their clothes, and change on the fly, in GTA VI

Like changing outfits in Hitman, on PC:

1. **Knock someone out**, walk up to them and press **D-pad right**.
2. You **put their clothes on**. They are left in plain underwear.
3. The outfit goes **in your bag**. Change into it again whenever you like, from the **Items wheel**.

It only changes how you look: nobody is fooled by a disguise yet.

A free, open-source [VIper](https://gitlab.com/viper-mods-group/viper) mod for story mode, game build 1.0.2.1.

## Features

- **Take an outfit** from any grown person who is knocked out or dead.
- **Outfit bag:** 12 outfits each for Jason and Lucia, remembered after you quit.
- **Quick change on the wheel:** highlight the hanger on the Items wheel and your outfits are listed beside it. Choose one
  with D-pad up and down, and let go.
- **Change in a vehicle too**, once it has stopped.
- **Save Current Outfit:** keep what you have on now. Scuba gear is saved whole, with its tank, light, flippers, harpoon
  gun and metal detector.
- **Names that make sense**, like "Military Shirt & Jeans". Or give an outfit your own name.
- **Keep Me Dressed:** puts your last outfit back on when a mission or a load leaves you without trousers.
- **Change Back:** your own clothes again.

## Controls

| | Controller | Keyboard |
|---|---|---|
| Take the outfit | D-pad right | E |
| Choose on the Items wheel (on the hanger) | D-pad up and down | Up and down |
| Open the bag (on the hanger) | Y / Triangle | O |

Everything is in the mod menu too. There you can also turn off leaving people in underwear: they then keep a copy of their
clothes.

## Install on LMB

This is the setup the mod was tested on.

1. Download `Outfit-Swap-VI-v0.6.5.zip` from this page's **Releases** and extract it.
2. Close the game.
3. Copy `viper_outfit_swap.dll` into `%LOCALAPPDATA%\VIper\mods`. Create the folder if it isn't there.
4. Copy `LMB\lmb_throw_loader.dll` into the `mods` folder of your LMB folder, the one with `larp.exe`. It is
   the same file in all my mods. **Replace it if you have one from before 31 December 2026**: older ones don't start
   this mod.
5. Optional: copy `LMB\viper.toml` next to `larp.exe` for the R3 + D-pad down menu. Without it, the menu is View +
   D-pad down. If you already have that file, copy the lines over instead.
6. Start the game.

To uninstall, close the game and delete `viper_outfit_swap.dll`. Delete `lmb_throw_loader.dll` too if you don't use any of my
other mods.

**Other runtimes** (Darner, VIctory, LARP and so on) are untested. Install VIper, copy the mod into
`%LOCALAPPDATA%\VIper\mods`, and leave `lmb_throw_loader.dll` out.

**Nothing happens?** Look for `lmb_throw_loader.log` and `viper-outfit-swap.log` in LMB's `mods` folder. If they aren't there, check
steps 3 and 4. When you report a problem, attach both.

Windows' Smart App Control can block mods like this one, because the files aren't signed. If it does, the mod doesn't
start. Windows then shows a notification, or you can look in Windows Security under App & browser control.

## Known limits

- This is an early version. Choose Change Back before you save the game.
- It never works on children or animals. Someone who can't be given underwear keeps those clothes on.
- Clothes are made for one body. Taking women's clothes as Jason, or men's as Lucia, is off by default, as they may look
  broken.

## More of my mods

- [Headhunter VI](https://github.com/Anonymize242/headhunter-vi): Hitman's melee throw: snap to the head and throw
- [Drop Pin Saves QoL](https://github.com/Anonymize242/drop-pin-saves): save anywhere and load right where you were
- [Phone Dialer VI](https://github.com/Anonymize242/phone-dialer-vi): a dial pad on the phone, with police, ambulance, fire and a mechanic
- [Call Vehicle VI](https://github.com/Anonymize242/call-vehicle-vi): have your vehicles brought to you, or put any vehicle next to you

## Building

    rustup target add x86_64-pc-windows-msvc
    cargo build --release --locked

Tests: `cargo test --lib --target <your host target>`. The source of the LMB loader is in
[Headhunter VI](https://github.com/Anonymize242/headhunter-vi/tree/main/lmb-loader).

## Credits and licence

GPL-3.0-or-later. Built with [VIper](https://gitlab.com/viper-mods-group/viper). The outfit list next to the wheel
(`src/list.gfx`) and the list of clothing sets (`src/npc_cache.bin`) are from VIper's appearance menu, unchanged. The
clothing tables are read the way that menu and VIper's `npc-slot-unequip` example read them.

No game files are included. Not affiliated with Rockstar Games, Take-Two Interactive or IO Interactive.
