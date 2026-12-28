# ok_kofmi2_pak_builder

Makes The King of Fighters: Maximum Impact 2's game pak for [OpenKumite](https://github.com/openkumite/openkumite) from
your own PlayStation 2 disc (Europe and Australia, SLES-54255).

[Download `kofmi2.builder`](https://github.com/openkumite/ok_kofmi2_pak_builder/releases/latest) and add it in OpenKumite
(GAME DATA, GAME PAKS, ADD A PAK OR BUILDER), then choose your disc. Or make the pak from source:

```sh
sh build_logic.sh
cargo run --release -- kofmi2 kofmi2.pak --kofmi2 "/path/to/disc.iso"
```

Open the pak with `openkumite kofmi2.pak`, or add it in the launcher. It holds data from your disc: keep it for your own
use. It takes about 875 MB; without the music, about 600 MB.

## The game

All 38 fighters with both costumes, 33 arenas, the disc's music and sounds. VS CPU, VS PLAYER, PRACTICE, ARCADE (eight
fights), and a gallery of every motion.

| | Keyboard |
| --- | --- |
| Punches, light and heavy | U, I |
| Kicks, light and heavy | J, K |
| Guard | hold back, or the guard button |
| Roll, sidestep | U + J, with or without a direction |
| Throw | near, forward or back with I or K |
| Run, step back | forward or back twice |

Special moves are the disc's own commands: quarter circles, charges, follow-ups. Super moves take one of the three stocks of
power.

## From the disc, and not

- **From the disc**: each command and its motion; when a move hits, for how much, where, and how it is guarded; how far it
  carries; when the next may start; the staggers, guards and falls; the sounds.
- **Estimated**: the life total, reach, the speed of walking and jumping, power, projectiles (drawn as light), the
  computer's play, and which of the common sounds are for hits and guards. Which commands are grabs is told by their looks,
  so a counter may pass for one.
- **Left out**: the other colors, voices, the effects' models, commands of a fighter's special states, two scenes of the
  challenges without a ring, and loose things in arenas (curtains, statues, birds) that the game's program puts in place.

## The project

- `game/`: the game's logic (rules, menus, picture)
- `build_logic.sh`: builds the logic as WASM into `logic/` (not in git), which goes into the pak
- `src/`: the pak builder. [ok_kofmi2_converter](https://github.com/openkumite/ok_kofmi2_converter) reads the disc

`sh check.sh` runs every check. With `KOFMI2_DISC` (the disc image), `OK_KOFMI2_PAK` (a pak) and `OPENKUMITE` (the engine's
program), the tests use them too.
