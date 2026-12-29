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
        "blows":[
            {"guard":0,"part":0,"reaction":255,"of":0,"damage":0,"through":0,"knock":0,"power":0},
            {"guard":0,"part":0,"reaction":1,"of":0,"damage":8,"through":0,"knock":30,"power":3},
            {"guard":2,"part":2,"reaction":1,"of":0,"damage":8,"through":0,"knock":30,"power":3},
            {"guard":1,"part":0,"reaction":1,"of":0,"damage":8,"through":0,"knock":30,"power":3},
            {"guard":0,"part":0,"reaction":7,"of":1,"damage":12,"through":10,"knock":60,"power":3},
            {"guard":0,"part":0,"reaction":36,"of":0,"damage":25,"through":0,"knock":90,"power":3},
            {"guard":0,"part":0,"reaction":0,"of":0,"damage":10,"through":0,"knock":30,"power":3},
            {"guard":0,"part":0,"reaction":22,"of":0,"damage":40,"through":0,"knock":99,"power":3}],
        "motions":{
            "225":{"hits":[[5,8,1,1]],"open":14},"229":{"hits":[[5,8,1,2]],"open":14},"233":{"hits":[[5,20,1,3]]},
            "300":{"effects":[[12,5,0,[20,116,0,500,10,4]]]},
            "301":{"hits":[[14,15,1,5]],"victims":[305,305,305],"hold":[2,65535]},
            "302":{"hits":[[8,12,1,6]]},"303":{"hits":[[8,12,1,7]]},"304":{"hits":[[4,6,1,6]]},
            "305":{"path":[60,60,100,120],"up":[90,90,120,10]}}}"#;
    let mut f: moves::Fighter = serde_json::from_str(one).unwrap();
    for (n, m) in &mut f.motions {
        m.frames = if *n < 300 { 24 } else { 40 };
    }
    // staggers, guards, falls and getting up
    for n in (38..75).chain(100..210).chain([28, 29, 30, 31, 32, 33, 37, 20, 9, 12]) {
        f.motions.entry(n).or_default().frames = 16;
    }
    f.prepare();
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
        [f.players[0].hp, f.players[1].hp]
    };
    assert_eq!(hit(1, 0), [LIFE, LIFE - 80]);
    let both = {
        let mut f = close(Mode::Versus);
        hold(&mut f, &all, 30, 1, 1);
        [f.players[0].hp, f.players[1].hp]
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
    // (a tenth of it goes through a guard)
    assert_eq!((shoot(0), shoot(button::TARGET)), (LIFE - 120, LIFE - 12));
    // a grab goes through a guard
    let mut f = close(Mode::Versus);
    let half =
        [button::RIGHT, button::RIGHT | button::DOWN, button::DOWN, button::DOWN | button::LEFT, button::LEFT | 2];
    for pad in half {
        hold(&mut f, &all, 2, pad, button::TARGET);
    }
    hold(&mut f, &all, 6, 0, button::TARGET);
    let (from, p) = (f.players[0].pos.x, &f.players[1]);
    assert_eq!((p.action, p.motion, p.hp), (Action::Held, 305, LIFE));
    assert!(p.pos.x > from + 0.5, "the disc has it before who throws");
    hold(&mut f, &all, 44, 0, 0);
    let p = &f.players[1];
    assert_eq!((p.hp, p.action), (LIFE - 250, Action::Down), "{}", p.motion);
    assert!((p.pos.x - from - 1.2).abs() < 0.3, "{} {from}", p.pos.x);
    hold(&mut f, &all, 90, 0, 0);
    assert!(f.players.iter().all(|p| p.action == Action::Idle && p.held.is_none() && p.holds.is_none()));
}

#[test]
fn who_waits_for_a_blow_takes_the_hand_that_gives_it() {
    let mut all = fighters();
    all[0].motions.get_mut(&302).unwrap().goes = Some(moves::Goes::Counter(301));
    let mut f = close(Mode::Versus);
    f.players[1].begin(302, 10, false);
    hold(&mut f, &all, 60, 1, 0);
    assert_eq!([f.players[0].hp, f.players[1].hp], [LIFE - 250, LIFE]);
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
            let clips: HashSet<_> = data.model(g.picks[0]).clips.iter().map(|c| c.about().0).collect();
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
    // four of the real ones at once, drawn now and then
    for (ids, teams) in [([0, 11, 3], false), ([1, 24, 14], false), ([5, 26, 30], true)] {
        let mut ids = ids.to_vec();
        ids.push(23);
        let f = brawl(&app.data.fighters, &ids, teams);
        app.session.party.picks = std::array::from_fn(|i| Pick { id: ids[i], costume: i % 2 });
        app.session.game = Some(f);
        app.session.page = Page::Battle;
        app.draw(size)?;
    }
    app.session.game = None;
    app.session.picks[0] = Pick::default();
    app.session.bout = 0;
    app.session.start(&app.data, Mode::Arcade);
    let mut met = HashSet::new();
    for _ in 0..LADDER {
        assert!(met.insert(app.session.picks[1].id) && app.session.picks[1].id != 0);
        let f = app.session.game.as_mut().unwrap();
        f.phase = Phase::Result(60);
        f.wins = vec![2, 0];
        app.session.tick(&app.data, &key(Key::Start));
    }
    assert_eq!(app.session.page, Page::Clear);
    Ok(())
}

/// What each command does to one who stands there, near or far. Needs the converted data.
#[test]
fn every_command_does_something() {
    let Some(root) = std::env::var_os("KOFMI2_ASSETS") else { return };
    let Ok(bytes) = std::fs::read(std::path::Path::new(&root).join("manifest.json")) else { return };
    let mut data: Catalog = serde_json::from_slice(&bytes).unwrap();
    data.fighters.iter_mut().for_each(moves::Fighter::prepare);
    let all = &data.fighters;
    let (mut good, mut idle) = (0, vec![]);
    for (id, f) in all.iter().enumerate() {
        let commands: std::collections::BTreeMap<u16, &moves::Command> =
            f.commands.iter().map(|c| (c.motion, c)).collect();
        for (&motion, c) in &commands {
            let mut best = [0; 2];
            for (k, gap) in [0.8, 2.2].into_iter().enumerate() {
                for air in [false, true] {
                    let mut g = Fight::new(all, Mode::Versus, [id, 0]);
                    g.phase = Phase::Play;
                    g.players[0].pos.x = -gap / 2.;
                    g.players[1].pos.x = gap / 2.;
                    g.players[0].begin(motion, c.class, air);
                    for _ in 0..400 {
                        g.tick(all, &Input::default());
                    }
                    best[k] = best[k].max(g.players[1].life - g.players[1].hp);
                }
            }
            if best == [0; 2] {
                idle.push(format!("{id}:{motion} c{} {:?}", c.class, f.motion(motion).goes))
            } else {
                good += 1
            }
        }
    }
    // the others only move, change the stance or wait for a blow
    assert!(good >= 790 && idle.len() < 60, "{good} do, {} do not: {idle:#?}", idle.len());
}

/// Everybody at once: a match among computers, two of the same running side by side.
fn brawl(all: &[moves::Fighter], ids: &[usize], teams: bool) -> Fight {
    let mut pair = [Fight::among(all, Mode::Party, ids, teams), Fight::among(all, Mode::Party, ids, teams)];
    for f in &mut pair {
        (f.humans, f.seed) = (0, 77 + ids[0] as u32);
    }
    let (mut hits, mut changes) = (0, 0);
    let throws = ids.iter().flat_map(|&id| all[id].motions.values()).filter(|m| m.victims.is_some());
    let throw = throws.map(|m| m.hits.len() as u8).max().unwrap_or(0);
    let mut foes: Vec<_> = pair[0].players.iter().map(|p| p.foe).collect();
    for _ in 0..60_000 {
        let [a, b] = &mut pair;
        let event = a.tick(all, &Input::default());
        assert_eq!(event, b.tick(all, &Input::default()));
        assert_eq!(a.hash(), b.hash());
        hits += u32::from(matches!(event, Event::Hit(_)));
        for (i, p) in a.players.iter().enumerate() {
            // (the highest throw of the disc lets go at 9.2 m)
            assert!(p.pos.length() <= 3.901 && (0. ..10.).contains(&p.height));
            assert!(p.foe != i && a.side(p.foe) != a.side(i));
            // together they let everybody down again, but a throw that began goes to its end
            assert!(p.combo <= 6 + throw, "{}", p.motion);
            changes += u32::from(p.foe != foes[i]);
            foes[i] = p.foe;
        }
        if a.finished() {
            break;
        }
    }
    let [f, _] = pair;
    eprintln!("{ids:?} teams {teams} {:?}: {hits} hits, {changes} new foes, {} s", f.wins, f.ticks / 60);
    assert!(f.finished() && hits > 5 && changes > 0, "{ids:?}");
    f
}

#[test]
fn three_and_four_fight_to_the_end() {
    let all = fighters();
    for (n, teams) in [(3, false), (4, false), (4, true)] {
        let f = brawl(&all, &[0; 4][..n], teams);
        assert_eq!(f.wins.len(), if teams { 2 } else { n });
    }
}

#[test]
fn blows_meet_every_opponent_and_no_partner() {
    let all = fighters();
    // the second and the third stand in the way of the first one's punch
    for teams in [false, true] {
        let mut f = Fight::among(&all, Mode::Party, &[0; 4], teams);
        (f.phase, f.humans) = (Phase::Play, 4);
        for n in 0..12 {
            // bodies push each other away: hold them there
            for (p, at) in f.players.iter_mut().zip([[0., 0.], [0.9, 0.2], [0.9, -0.2], [-3., 2.]]) {
                p.pos = at.into();
            }
            f.tick(&all, &pads(u16::from(n < 2), 0));
        }
        let hurt: Vec<_> = f.players.iter().map(|p| p.hp < LIFE).collect();
        assert_eq!(hurt, [false, true, !teams, false]);
    }
    // one is out: the others go on, and the last side wins
    let mut f = Fight::among(&all, Mode::Party, &[0; 4], true);
    (f.phase, f.humans) = (Phase::Play, 4);
    f.players[1].hp = 0;
    f.tick(&all, &Input::default());
    assert_eq!(f.phase, Phase::Play);
    assert_eq!([f.players[0].foe, f.players[2].foe], [3, 3]);
    f.players[3].hp = 0;
    assert_eq!(f.tick(&all, &Input::default()), Event::Finish(0));
    assert_eq!(f.wins, [1, 0]);
}

/// Enough of a catalog for the pages: the same fighter behind every face.
fn catalog() -> Catalog {
    Catalog {
        pack: "kofmi2".into(),
        format: 3,
        fighters: (0..FACES.len()).flat_map(|_| fighters()).collect(),
        arenas: vec![Arena { id: "st01a".into(), file: String::new(), clips: vec![], loops: vec![] }],
        pictures: vec![],
        music: vec![],
        effects: Default::default(),
        art: [("g_meter000".to_owned(), (1, [256., 128.]))].into(),
    }
}
fn paint(data: &Catalog, g: &Session) {
    let scene = sdk::scene::Scene::new([0., 1., 5.], [0., 1., 0.], 0.6);
    assert!(!ui::draw(data, g, &scene, [1280., 800.]).is_empty());
}

/// What the engine does for a room, without a network: a frame is played once all have sent theirs.
#[derive(Default)]
struct Hall {
    setup: String,
    sent: [std::collections::VecDeque<(u16, u32)>; 3],
    waiting: [bool; 3],
    frames: [usize; 3],
    past: Vec<[u16; 4]>,
    left: usize,
}
#[test]
fn a_room_plays_the_same_match_for_all() {
    use std::{cell::RefCell, rc::Rc};
    let hall = Rc::new(RefCell::new(Hall::default()));
    let turn = Rc::new(std::cell::Cell::new(0usize));
    let (h, me) = (hall.clone(), turn.clone());
    sdk::set_handler(move |call| {
        let (h, i) = (&mut *h.borrow_mut(), me.get());
        match call {
            Call::FileSize(_) | Call::SaveRead(_) => None,
            Call::RoomOpen { host, code, players, setup, .. } => {
                assert_eq!((code, players), ("00000", 3));
                if host {
                    h.setup = setup.into();
                }
                Some(vec![])
            }
            Call::RoomLeave => {
                h.left += 1;
                Some(vec![])
            }
            Call::RoomState if h.setup.is_empty() => postcard::to_allocvec(&sdk::Room::Waiting { connected: 1 }).ok(),
            Call::RoomState => {
                postcard::to_allocvec(&sdk::Room::Playing { seat: i as u8, setup: h.setup.clone() }).ok()
            }
            Call::RoomAdvance { pad, hash } => {
                assert_eq!(pad & !0x1ff, 0);
                if !std::mem::replace(&mut h.waiting[i], true) {
                    h.sent[i].push_back((pad, hash));
                }
                let n = h.frames[i];
                if h.past.len() == n && h.sent.iter().all(|s| !s.is_empty()) {
                    let all: Vec<_> = h.sent.iter_mut().filter_map(|s| s.pop_front()).collect();
                    assert!(all.iter().all(|a| a.1 == all[0].1), "different states in frame {n}");
                    h.past.push([all[0].0, all[1].0, all[2].0, 0]);
                }
                let frame = h.past.get(n).copied();
                if frame.is_some() {
                    h.frames[i] += 1;
                    h.waiting[i] = false;
                }
                postcard::to_allocvec(&frame).ok()
            }
            Call::Exit(e) | Call::Log(e) => panic!("{e}"),
            _ => Some(vec![]),
        }
    });
    let data = catalog();
    let mut games = [0; 3].map(|_| Session::new(data.arenas.len()));
    for (i, g) in games.iter_mut().enumerate() {
        turn.set(i);
        g.party.open(if i == 0 { Way::Host } else { Way::Join }, Rule::Free);
        g.go(Page::Party);
        g.party.setup.humans = 3;
        g.party.code = [0; 5];
        g.party.row = g.party.rows().len() - 1;
        g.tick(&data, &Input::default());
        g.tick(&data, &pads(button::START, 0));
    }
    let (mut seen, mut guarded) = (0, false);
    for t in 0..6000u32 {
        for (i, g) in games.iter_mut().enumerate() {
            turn.set(i);
            let pad = match t {
                0..20 => 0,
                20..24 if i > 0 => button::RIGHT,
                40..44 => button::START,
                44..160 => 0,
                _ if (t / 40 + i as u32).is_multiple_of(3) => [button::RIGHT, button::LEFT, button::UP][i],
                _ => [1, 4, 2, button::TARGET][(t as usize / 20 + i) % 4] * u16::from(t % 20 < 5),
            };
            g.tick(&data, &pads(pad, 0));
            // nobody can pause a room
            if t == 300 {
                g.tick(&data, &key(Key::Start));
            }
            guarded |= g.game.as_ref().is_some_and(|f| f.players[i].action == Action::Guard);
        }
        seen += u32::from(games.iter().all(|g| g.game.is_some()));
        if t == 200 {
            for (i, g) in games.iter().enumerate() {
                let f = g.game.as_ref().expect("a match");
                assert_eq!((f.players.len(), f.humans, g.party.seat), (4, 3, i));
                paint(&data, g);
            }
        }
    }
    eprintln!("{seen} ticks in a room, {:?}", games[0].game.as_ref().map(|f| (f.wins.clone(), f.ticks)));
    assert!(seen > 1000 && guarded, "{seen}");
    // SELECT twice leaves
    turn.set(0);
    games[0].party.phase = party::Phase::Battle;
    games[0].party.close("");
    assert_eq!((hall.borrow().left, games[0].party.phase), (1, party::Phase::Setup));
}

#[test]
fn the_party_pages_work_with_a_pad_alone() {
    use button::{DOWN, LEFT, RIGHT, START, UP};
    sdk::set_handler(|call| match call {
        Call::FileSize(_) | Call::SaveRead(_) => None,
        _ => Some(vec![]),
    });
    let data = catalog();
    let mut g = Session::new(data.arenas.len());
    let press = |g: &mut Session, bit: u16| {
        // as the engine sends it: the pad and, for the menus, a key
        let key = [(UP, Key::Up), (DOWN, Key::Down), (LEFT, Key::Left), (RIGHT, Key::Right), (START, Key::Start)];
        let keys = key.iter().filter(|k| k.0 == bit).map(|k| (0, k.1)).collect();
        g.tick(&data, &Input { pads: [bit, 0, 0, 0], keys, ..Default::default() });
        g.tick(&data, &Input::default());
    };
    // the menu's fourth, fifth and sixth lines
    for (n, way, rule) in [(3, Way::Here, Rule::Free), (4, Way::Here, Rule::Teams), (5, Way::Host, Rule::Free)] {
        g.go(Page::Menu);
        g.cursor = 0;
        for _ in 0..n {
            press(&mut g, DOWN);
        }
        press(&mut g, START);
        assert_eq!((g.page, g.party.way, g.party.setup.rule), (Page::Party, way, rule));
        assert_eq!(g.party.setup.fighters, 4);
        paint(&data, &g);
    }
    // the host's room code, then the server
    g.party.code = [0; 5];
    for _ in 0..5 {
        press(&mut g, DOWN);
    }
    for b in [START, UP, UP, RIGHT, DOWN, START] {
        press(&mut g, b);
    }
    assert_eq!(g.party.code(), "29000");
    for b in [DOWN, START, RIGHT, UP, START] {
        press(&mut g, b);
    }
    assert_eq!(g.party.server(), "137.000.000.001:03536");
    // a name typed on a keyboard takes its place
    press(&mut g, START);
    g.tick(&data, &Input { text: "wss://a.example".into(), ..Default::default() });
    paint(&data, &g);
    press(&mut g, START);
    assert_eq!(g.party.server(), "wss://a.example");
    // every mode here, to the match and back
    for (rule, count) in [(Rule::Free, 4), (Rule::Teams, 4), (Rule::Duel, 2)] {
        g.party.open(Way::Here, rule);
        g.party.setup.fighters = count;
        g.party.row = g.party.rows().len() - 1;
        g.tick(&data, &Input::default());
        press(&mut g, START);
        assert_eq!(g.party.phase, party::Phase::Select);
        paint(&data, &g);
        for b in [RIGHT, DOWN, 1, 2, START] {
            press(&mut g, b);
        }
        let f = g.game.as_ref().expect("a match");
        assert_eq!((g.page, f.mode, f.players.len(), f.teams), (Page::Battle, Mode::Party, count, rule == Rule::Teams));
        // the engine sends the key of the START that began it a tick later
        g.tick(&data, &key(Key::Start));
        assert!(!g.game.as_ref().is_some_and(|f| f.paused));
        for t in 0..900 {
            g.tick(&data, &Input::default());
            if t % 100 == 0 {
                paint(&data, &g);
            }
        }
        g.tick(&data, &key(Key::Back));
        assert_eq!((g.page, g.party.phase), (Page::Party, party::Phase::Setup));
    }
    g.tick(&data, &key(Key::Back));
    assert_eq!(g.page, Page::Menu);
}
