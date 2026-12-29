use super::*;
use crate::fight::{Action, Phase};
use sdk::Call;
use std::{collections::HashSet, fs::File, io::BufReader};

/// In tenths, as the fight counts.
const LIFE: u16 = 2000;
const BACK: u16 = button::RIGHT;

fn key(k: Key) -> Input {
    Input { keys: vec![(0, k)], ..Default::default() }
}
fn pads(a: u16, b: u16) -> Input {
    Input { pads: [a, b, 0, 0], ..Default::default() }
}
/// A quarter circle's projectile, a half circle's grab, a charge, a super, and three normals.
fn fighters() -> Vec<moves::Fighter> {
    let one = r#"{"name":"A","costumes":[{"file":"","clips":[]},{"file":"","clips":[]}],
        "commands":[
            {"id":1,"class":8,"after":255,"steps":[[2,0,0],[3,0,0],[6,1,0]],"motion":300},
            {"id":2,"class":9,"after":255,"steps":[[6,0,0],[3,0,0],[2,0,0],[1,0,0],[4,2,0]],"motion":301},
            {"id":3,"class":8,"after":255,"steps":[[4,0,1],[6,4,0]],"motion":302},
            {"id":4,"class":20,"after":255,"steps":[[2,0,0],[3,0,0],[6,0,0],[2,0,0],[3,0,0],[6,1,0]],"motion":303,"cost":1},
            {"id":5,"class":2,"after":1,"steps":[[5,2,0]],"motion":304}],
        "motions":{
            "225":{"damage":8,"knock":30,"reaction":1,"hits":[[5,8,1]],"open":14},
            "229":{"damage":8,"knock":30,"reaction":1,"guard":2,"part":2,"hits":[[5,8,1]],"open":14},
            "233":{"damage":8,"knock":30,"reaction":1,"guard":1,"hits":[[5,20,1]]},
            "300":{"damage":12,"knock":60,"reaction":7,"effect":12},
            "301":{"damage":25,"knock":90},"302":{"damage":10,"hits":[[8,12,1]]},
            "303":{"damage":40,"knock":99,"reaction":22,"hits":[[8,12,1]]},"304":{"damage":10,"hits":[[4,6,1]]}}}"#;
    let mut f: moves::Fighter = serde_json::from_str(one).unwrap();
    for (n, m) in &mut f.motions {
        m.frames = if *n < 300 { 24 } else { 40 };
    }
    // staggers, guards, falls and getting up
    for n in (38..75).chain(100..210).chain([28, 29, 30, 31, 32, 33, 37, 20, 9, 12]) {
        f.motions.entry(n).or_default().frames = 16;
    }
    vec![f]
}
fn close(mode: Mode) -> Fight {
    let mut f = Fight::new(&fighters(), mode, [0, 0]);
    f.phase = Phase::Play;
    f.players[0].pos.x = -0.45;
    f.players[1].pos.x = 0.45;
    f
}
fn hold(f: &mut Fight, all: &[moves::Fighter], ticks: u32, a: u16, b: u16) {
    for _ in 0..ticks {
        f.tick(all, &pads(a, b));
    }
}

#[test]
fn trades_and_guards() {
    let all = fighters();
    let hit = |a, b| {
        let mut f = close(Mode::Versus);
        // directions first, so that the hit finds the guard up
        hold(&mut f, &all, 3, a & 0xf0, b);
        hold(&mut f, &all, 30, a, b);
        f.players.map(|p| p.hp)
    };
    assert_eq!(hit(1, 0), [LIFE, LIFE - 80]);
    let both = {
        let mut f = close(Mode::Versus);
        hold(&mut f, &all, 30, 1, 1);
        f.players.map(|p| p.hp)
    };
    // each is hit in the middle of a move: a counter
    assert_eq!(both, [LIFE - 100; 2]);
    assert_eq!(hit(1, button::TARGET), [LIFE; 2]);
    assert_eq!(hit(1, BACK), [LIFE; 2]);
    // a low one goes under a standing guard
    assert_eq!(hit(1 | button::DOWN, button::TARGET), [LIFE, LIFE - 80]);
    assert_eq!(hit(1 | button::DOWN, BACK | button::DOWN), [LIFE; 2]);
}

#[test]
fn commands_come_from_the_stick() {
    use button::{DOWN, LEFT, RIGHT};
    let all = fighters();
    let run = |steps: &[(u16, u32)]| {
        let mut f = Fight::new(&all, Mode::Practice, [0, 0]);
        for &(pad, n) in steps {
            hold(&mut f, &all, n, pad, 0);
        }
        f.players[0].motion
    };
    let quarter = [(DOWN, 3), (DOWN | RIGHT, 3), (RIGHT, 3)];
    assert_eq!(run(&[&quarter[..], &[(RIGHT | 1, 2)]].concat()), 300);
    assert_eq!(run(&[&quarter[..2], &[(RIGHT | 1, 2)]].concat()), 300);
    assert_eq!(run(&[(RIGHT, 3), (RIGHT | DOWN, 3), (DOWN, 3), (DOWN | LEFT, 3), (LEFT, 2), (LEFT | 2, 2)]), 301);
    assert_eq!(run(&[(LEFT, 40), (RIGHT, 2), (RIGHT | 4, 2)]), 302);
    assert_ne!(run(&[(LEFT, 10), (RIGHT, 2), (RIGHT | 4, 2)]), 302, "not charged");
    assert_ne!(run(&[(DOWN, 3), (DOWN | RIGHT, 30), (RIGHT, 3), (RIGHT | 1, 2)]), 300, "too slow");
    // without power the super's command is the special's
    assert_eq!(run(&[&quarter[..], &quarter[..], &[(RIGHT | 1, 2)]].concat()), 300);
    let mut f = Fight::new(&all, Mode::Practice, [0, 0]);
    f.players[0].power = 100;
    for (pad, n) in [&quarter[..], &quarter[..], &[(RIGHT | 1, 2)]].concat() {
        hold(&mut f, &all, n, pad, 0);
    }
    assert_eq!((f.players[0].motion, f.players[0].power), (303, 0));
    // the second player's directions are mirrored, and a follow-up needs its first part
    let mut f = Fight::new(&all, Mode::Versus, [0, 0]);
    f.phase = Phase::Play;
    for (pad, n) in [(2, 1), (0, 40), (DOWN, 3), (DOWN | LEFT, 3), (LEFT, 1), (LEFT | 1, 6), (0, 3), (2, 2)] {
        hold(&mut f, &all, n, 0, pad);
        if n == 6 {
            assert_eq!(f.players[1].motion, 300);
        }
    }
    assert_eq!(f.players[1].motion, 304);
}

#[test]
fn projectiles_and_grabs() {
    let all = fighters();
    let shoot = |b| {
        let mut f = Fight::new(&all, Mode::Versus, [0, 0]);
        f.phase = Phase::Play;
        for (pad, n) in [(button::DOWN, 3), (button::DOWN | button::RIGHT, 3), (button::RIGHT | 1, 2), (0, 60)] {
            hold(&mut f, &all, n, pad, b);
        }
        assert!(f.shots.is_empty());
        f.players[1].hp
    };
    assert_eq!((shoot(0), shoot(button::TARGET)), (LIFE - 120, LIFE));
    // a grab goes through a guard
    let mut f = close(Mode::Versus);
    let half =
        [button::RIGHT, button::RIGHT | button::DOWN, button::DOWN, button::DOWN | button::LEFT, button::LEFT | 2];
    for pad in half {
        hold(&mut f, &all, 2, pad, button::TARGET);
    }
    hold(&mut f, &all, 20, 0, button::TARGET);
    assert_eq!(f.players[1].hp, LIFE - 250);
}

#[test]
fn a_combo_does_less_with_each_new_move() {
    let all = fighters();
    let mut f = close(Mode::Versus);
    // near enough for both, though the first pushes away
    f.players[1].pos.x = 0.3;
    // the second one lands while the first still staggers
    for (pad, n) in [(1, 2), (0, 13), (button::DOWN | 1, 2), (button::DOWN, 14)] {
        hold(&mut f, &all, n, pad, 0);
    }
    assert_eq!(LIFE - f.players[1].hp, 80 + 68);
    // short and full jumps by how long up is held
    let top = |ticks| {
        let mut f = Fight::new(&all, Mode::Practice, [0, 0]);
        let mut top = 0f32;
        for i in 0..60 {
            hold(&mut f, &all, 1, if i < ticks { button::UP } else { 0 }, 0);
            top = top.max(f.players[0].height);
        }
        top
    };
    assert!((top(2) - 1.07).abs() < 0.02 && (top(9) - 1.54).abs() < 0.02, "{} {}", top(2), top(9));
}

#[test]
fn every_fighter_has_a_face() {
    assert_eq!(FACES.iter().collect::<HashSet<_>>().len(), FACES.len());
    assert!(FACES.iter().all(|&f| f < FACES.len()));
}

#[test]
fn practice_heals_and_focus_loss_pauses() {
    let all = fighters();
    let mut f = close(Mode::Practice);
    hold(&mut f, &all, 20, 1, 0);
    assert_eq!(f.players[1].hp, LIFE - 80);
    f.tick(&all, &Input { blurred: true, ..Default::default() });
    let ticks = f.ticks;
    hold(&mut f, &all, 140, 0, 0);
    assert_eq!(f.ticks, ticks);
    f.tick(&all, &key(Key::Start));
    hold(&mut f, &all, 140, 0, 0);
    assert_eq!((f.players[1].hp, f.time), (LIFE, fight::CLOCK));
}

#[test]
fn knockout_and_timeout() {
    let all = fighters();
    let mut f = close(Mode::Versus);
    f.players[1].hp = 1;
    hold(&mut f, &all, 18, 1, 0);
    assert_eq!(f.wins, [1, 0]);
    hold(&mut f, &all, 100, 0, 0);
    assert_eq!((f.players[0].action, f.players[1].action), (Action::Win, Action::Down));
    hold(&mut f, &all, 190, 0, 0);
    assert_eq!((f.round, f.phase), (2, Phase::Play));
    f.time = 1;
    f.players[1].hp = 980;
    assert_eq!(f.tick(&all, &Input::default()), Event::Finish(0));
    hold(&mut f, &all, 46, 0, 0);
    assert_eq!(f.tick(&all, &key(Key::Start)), Event::Continue);
}

/// The rest needs a real pak: every arena, costume, motion and fight.
#[test]
fn a_real_pak() -> Result<()> {
    let Some(path) = std::env::var_os("OK_KOFMI2_PAK") else { return Ok(()) };
    let mut pak = kumite_pak::Pak::open(BufReader::new(File::open(path)?))?;
    sdk::set_handler(move |call| match call {
        Call::FileSize(name) => postcard::to_allocvec(&pak.size(name)?).ok(),
        Call::FileRead { path, from, len } => pak.read_part(path, from, len).ok(),
        Call::MeshMove { vertices, .. } | Call::Mesh { vertices, .. } => {
            assert!(vertices.as_chunks::<4>().0.iter().all(|v| f32::from_le_bytes(*v).is_finite()));
            Some(vec![])
        }
        Call::SoundFile(sdk::SoundFile { path, .. }) => {
            assert!(pak.size(path).is_some());
            Some(vec![])
        }
        Call::MusicFile(m) => {
            assert!(pak.size(m.path).is_some());
            Some(vec![])
        }
        Call::Exit(e) | Call::Log(e) => panic!("{e}"),
        _ => Some(vec![]),
    });
    let mut app = Player::open()?;
    let size = [1280., 720.];
    app.draw(size)?;
    app.session.go(Page::Stage);
    for i in 0..app.data.arenas.len() {
        app.session.arena = i;
        app.session.time = 37;
        assert!(!app.view.draw(&app.data, &app.session, 1.7)?.meshes.is_empty(), "arena {i}");
    }
    let count = app.data.fighters.len();
    let (mut shots, mut hits, mut seen) = (0, 0, HashSet::new());
    for id in 0..count {
        for costume in 0..2 {
            let (data, g) = (&app.data, &mut app.session);
            g.picks[0] = Pick { id, costume };
            g.go(Page::Gallery);
            g.time = 9;
            // every motion a fight can ask for is there, and a few are drawn
            let f = &data.fighters[id];
            let clips: HashSet<_> = data.model(g.picks[0]).clips.iter().map(|c| c.0.as_str()).collect();
            let commands = f.commands.iter().map(|c| c.motion);
            let shared =
                [0, 5, 9, 12, 15, 16, 18, 20, 28, 29, 30, 31, 32, 33, 37, 112, 117, 138, 170, 171, 182, 183, 206, 207];
            let staggers = (38..74).chain(120..124).chain(127..131).chain(134..138).chain(139..143);
            for n in commands.chain(shared).chain(staggers).chain(225..237).chain([241, 242, 244, 245]) {
                assert!(clips.contains(format!("motion_{n:03}").as_str()), "{} has no motion {n}", f.name);
            }
            for clip in (0..clips.len()).step_by(60) {
                g.clip = clip;
                app.view.draw(data, g, 1.7)?;
            }
        }
        // two computers finish a match, inside the arena
        let all = &app.data.fighters;
        let mut f = Fight::new(all, Mode::Demo, [id, (id + 1) % count]);
        for tick in 0..60_000 {
            assert!(tick < 50_000, "{id} never ends");
            match f.tick(all, &Input::default()) {
                Event::Leave => break,
                Event::Hit(_) => hits += 1,
                _ => {}
            }
            shots += f.shots.iter().filter(|s| s.age == 1).count();
            for p in &f.players {
                assert!(p.pos.length() <= fight::RADIUS + 0.001 && (0. ..4.).contains(&p.height), "{id}");
                if p.action == Action::Attack {
                    seen.insert((p.fighter, p.motion));
                }
            }
        }
        assert!(f.finished());
    }
    eprintln!("{hits} hits, {shots} projectiles, {} different moves", seen.len());
    app.session.picks[0] = Pick::default();
    app.session.bout = 0;
    app.session.start(&app.data, Mode::Arcade);
    let mut met = HashSet::new();
    for _ in 0..LADDER {
        assert!(met.insert(app.session.picks[1].id) && app.session.picks[1].id != 0);
        let f = app.session.game.as_mut().unwrap();
        f.phase = Phase::Result(60);
        f.wins = [2, 0];
        app.session.tick(&app.data, &key(Key::Start));
    }
    assert_eq!(app.session.page, Page::Clear);
    Ok(())
}
