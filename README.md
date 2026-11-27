# Worldtrip · 墨游天下

换机接续开发请先读[开发交接](docs/HANDOFF.md)。[完整游戏设计](DESIGN.md) · [羊皮纸三屏效果图](docs/mockups/shots/parchment.png)

A world-travel puzzle exploration game for Gizlet OS handhelds (R36S,
640×480), in Rust on raylib. You begin somewhere random on the real world's
land under blank parchment; walking spreads ink outward and draws the map.
Old locks give materials, the Workshop turns them into mounts, and lit
waystones let you travel back from the Atlas.

This is the first playable prototype. Its look follows the Frontier Survey
Parchment mockup (`docs/mockups/parchment.html`). The design is in
`DESIGN.md`.

## Play on a desktop

```sh
cargo run --release
```

Choose **Bay of Naples / 那不勒斯湾** on the title screen for the Roman aqueduct itinerary. Walk west from Nola to Ponti Rossi, turn the channel stones to fill the cistern, then summon a horse and ride to Puteoli. Use the Atlas to return to its lit waystone. Selecting Bay of Naples again resumes its own slot under `save/naples/`.

| Keys | Pad | What |
| --- | --- | --- |
| WASD / arrows | stick / D-pad | Walk (the stick's push sets the pace) |
| Space / Enter / K | A | Examine a site, choose |
| Backspace / J | B | Back |
| X / M / I | X | Atlas |
| Y / U | Y | Ride or dismount |
| Tab | Select | Workshop (language on the title) |
| Esc / P | Start | Pause menu |
| Q / E | L1 / R1 | Atlas zoom |

On macOS, left-click a reachable point in the world to walk there. The small ink ring marks the destination. Click again to retarget; using the stick, WASD or arrows takes over immediately. Footsteps or hoofprints briefly mark where you actually travelled, then fade; they are not a permanent route on the Atlas.

Progress goes to `./save` (`GIZLET_SAVE_DIR` on Gizlet OS): `progress.txt`
and the explored map in `fog.bin`.

Environment variables: `WORLDTRIP_WINDOW=WxH`, `WORLDTRIP_AUTOPILOT=1` (walks
to the sites, solves the stone and summons the horse by itself),
`WORLDTRIP_MUTE=1`, `WORLDTRIP_CPU_FOG=1` (no shaders), `GIZLET_LANG=en`.

Screenshots: `WORLDTRIP_CAPTURE=out.png WORLDTRIP_SCENE=world` renders one
frame and exits. Scenes are `title`, `world`, `reveal`, `atlas`, `puzzle`,
`workshop`, `codex`, `icon`, and the `ink-walk` / `ink-ride` movement checks; `WORLDTRIP_SEED` picks the journey and
`WORLDTRIP_AT` the moment.

## Tests

```sh
cargo test
cargo clippy --all-targets --workspace
```

## The world map

`assets/world/terrain.bin` (in Git LFS) is made by `tools/worldgen` from
Natural Earth's 1:10m land, minor islands, lakes and rivers (public domain).
The map is equirectangular from 80°N to 72°S, 16384×6912 cells, stored in
64×64-cell chunks compressed with LZ4.

```sh
mkdir -p /tmp/ne && cd /tmp/ne
for f in land minor_islands lakes rivers_lake_centerlines; do
  curl -LO https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_$f.geojson
done
cd -
cargo run --release -p worldgen -- /tmp/ne assets/world/terrain.bin
```

Forests, deserts and ice are placeholders from latitude and noise until
real biome and elevation data arrive.

## Gizlet OS

`scripts/package.sh` builds for aarch64 with zig and assembles the app folder
(see the script for what it needs).

## Licences

Code: MIT (see `LICENSE`; parts come from gizlet/overeaten). Fonts: Cinzel
and Noto Serif SC under the SIL Open Font License (`assets/fonts/`). Map
data: Natural Earth, public domain.
