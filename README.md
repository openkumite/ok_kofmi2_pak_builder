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

All 38 fighters with both costumes, 33 arenas, the disc's music and sounds. STORY (eight fights), SINGLE PLAY
against the computer, SINGLE VS for two, PARTY SINGLE VS (free for all) and PARTY TEAM VS (2 vs 2) for up to four, NETWORK
MATCH, PRACTICE, and PROFILE, a gallery of every motion.

| | Keyboard |
| --- | --- |
| Punches, light and heavy | U, I |
| Kicks, light and heavy | J, K |
| Guard | hold back, or the guard button |
| Roll, sidestep | U + J, with or without a direction |
| Throw | near, forward or back with I or K |
| Run, step back | forward or back twice |

Let go of up at once for a short jump; both jumps go further from a run. Special moves are the disc's own commands: quarter
circles, charges, follow-ups. Super moves take one to three stocks of power.

On a phone or tablet the touch pad works in the menus as in a fight.
Matches of four are much faster there with OpenKumite 0.14.1 or newer.

## Multiplayer

PARTY SINGLE VS is free for all with three or four, PARTY TEAM VS is players 1 and 3 against 2 and 4; NETWORK MATCH is
either of them, or 1 vs 1, between devices. The computer plays the empty places. On one device each player needs a gamepad;
two can share a keyboard.

Each fighter faces the nearest opponent and changes to another one between moves. Blows hit every opponent they reach, not
a partner. After six hits nobody can go on with a combo until the one who was hit is up again. The last side standing wins
the round, and two rounds the match. The disc has only matches of two at a time, so these rules and the camera are this pak's
own; the bars, the gauges and the letters are the disc's.

Up to four devices can play in a room. They meet through a [matchbox](https://github.com/johanhelsing/matchbox) server,
which one of you has to run:

```sh
cargo install matchbox_server
matchbox_server 0.0.0.0:3536
```

One player chooses HOST A ROOM and tells the others the code. They choose JOIN A ROOM, the same number of players and the
same code. All enter the address of the computer with the server under SERVER: confirm the row, then left and right pick a
digit and up and down change it. With a keyboard you can type a name such as `wss://example.org` instead. Everybody needs
the same version of OpenKumite and the same pak.

Without a relay server, this works in a local network and may fail between two homes. The pads arrive five ticks late, about
0.08 s, and a slow connection makes the match wait. Nobody can pause a room: press SELECT twice to leave it, which ends the
match for all.

## From the disc, and not

- **From the disc**: each command and its motion; when a move hits, for how much, where, and how it is guarded; how far it
  carries; when the next may start; the staggers, guards and falls; each fighter's life, speed and jumps; what a super
  costs and a hit gives; how a combo's damage falls and a counter's grows; how hair and clothes hang and swing; how
  throws move both, and which special moves go on with one; when an effect starts, where it flies and which blows it gives,
  and its pictures; when a motion makes which sound; the bars, menus, names and announcements.
- **Estimated**: reach, how large an effect is and which of its fighter's pictures it uses, the places of the pictures on
  the screen, the computer's play, and which of the common sounds are for hits and guards. Which commands wait for a blow or
  reach for a hold is told by their motions. A few effects do not say which blows they give: they give those of their move that
  nothing else uses.
- **Left out**: the other colors, the effects' models, the trails of limbs, commands of a fighter's special states, two scenes of the
  challenges without a ring, and the loose things in arenas (pillars and walls that break, windmills) that the game's
  program puts in place.

## The project

- `game/`: the game's logic (rules, menus, picture). `game/src/fight/guest.rs` lets
  [Cross-fight](https://github.com/openkumite/ok_crossfight_pak_builder) host the fighters
- `build_logic.sh`: builds the logic as WASM into `logic/` (not in git), which goes into the pak
- `src/`: the pak builder. [ok_kofmi2_converter](https://github.com/openkumite/ok_kofmi2_converter) reads the disc

`sh check.sh` runs every check. With `KOFMI2_DISC` (the disc image), `OK_KOFMI2_PAK` (a pak) and `OPENKUMITE` (the engine's
program), the tests use them too; with `KOFMI2_ASSETS` (the converter's output) they try every special move.

`openkumite kofmi2.pak --demo A,B,ARENA` opens a match of the computer against itself, all three counted from 0.
