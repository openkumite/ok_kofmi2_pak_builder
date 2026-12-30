//! Matches with the disc's own moves, here and between computers, and a motion gallery.
#![cfg_attr(not(feature = "game"), allow(dead_code))]
pub mod body;
mod cloth;
pub mod fight;
pub mod fx;
mod glb;
pub mod moves;
mod party;
mod pose;
mod shots;
mod ui;
pub mod view;

use anyhow::{Context, Result, bail, ensure};
use fight::{Event, Fight, Mode};
use kumite_sdk::{self as sdk, Game, Input, Key, MusicFile, button};
use party::{News, Party, Rule, Way};
use serde::Deserialize;

/// The menu's lines (ui.rs has their pictures).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    One(Mode),
    Many(Way, Rule),
    Gallery,
}
const MENU: [Line; 8] = [
    Line::One(Mode::Arcade),
    Line::One(Mode::Solo),
    Line::One(Mode::Versus),
    Line::Many(Way::Here, Rule::Free),
    Line::Many(Way::Here, Rule::Teams),
    Line::Many(Way::Host, Rule::Free),
    Line::One(Mode::Practice),
    Line::Gallery,
];
/// The menu shows a fight between computers after so many ticks.
const IDLE: u32 = 60 * 40;
const LADDER: usize = 8;
const COLUMNS: usize = 5;
/// The disc's sheet of faces.
const FACE: &str = "m_chr004";

/// The fighters in the order of the disc's sheet of faces.
pub const FACES: [usize; 38] = [
    0, 1, 3, 2, 4, 12, 6, 14, 8, 19, 9, 22, 10, 25, 11, 31, 13, 37, 15, 24, 7, 32, 5, 33, 27, 21, 35, 36, 16, 17, 18,
    20, 23, 26, 28, 29, 30, 34,
];

#[derive(Deserialize)]
pub struct Catalog {
    pack: String,
    format: u32,
    pub fighters: Vec<moves::Fighter>,
    pub arenas: Vec<Arena>,
    pictures: Vec<Picture>,
    music: Vec<Song>,
    #[serde(default)]
    pub effects: Effects,
    #[serde(skip)]
    art: ui::Art,
}
#[derive(Deserialize)]
pub struct Arena {
    pub id: String,
    pub file: String,
    clips: Vec<ArenaClip>,
    #[serde(skip)]
    pub loops: Vec<String>,
}
#[derive(Deserialize)]
struct ArenaClip {
    #[serde(default)]
    name: String,
    /// The first of its model's; the others are for moments of a fight.
    #[serde(default)]
    first: bool,
}
#[derive(Default, Deserialize)]
pub struct Effects {
    pub cells: fx::Cells,
}
#[derive(Deserialize)]
struct Picture {
    name: String,
    file: String,
}
#[derive(Deserialize)]
pub struct Song {
    name: String,
    pub file: String,
    #[serde(rename = "loop")]
    pub repeat: Option<[f64; 2]>,
}

impl Catalog {
    fn load() -> Result<Self> {
        let mut data = Self::parse(&sdk::file("assets/manifest.json").context("Missing converter manifest")?)?;
        data.fighters.iter_mut().for_each(moves::Fighter::prepare);
        Ok(data)
    }
    /// Without what the fighters' motions go on with ([`moves::Fighter::prepare`]).
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let mut data: Self = serde_json::from_slice(bytes)?;
        ensure!(
            data.pack == "kofmi2" && data.format == 3 && data.fighters.len() == FACES.len() && !data.arenas.is_empty(),
            "Rebuild this pak from the European disc"
        );
        for f in &data.fighters {
            ensure!(f.costumes.len() == 2, "{} has {} costumes", f.name, f.costumes.len());
        }
        // two scenes of the challenges have walls where the ring would be
        data.arenas.retain(|a| a.id != "st17a" && a.id != "st18a");
        for a in &mut data.arenas {
            a.loops = a.clips.iter().filter(|c| c.first).map(|c| c.name.clone()).collect();
        }
        Ok(data)
    }
    fn model(&self, p: Pick) -> &moves::Costume {
        &self.fighters[p.id].costumes[p.costume]
    }
    pub fn song(&self, arena: &Arena) -> Option<&Song> {
        let name = arena.song();
        self.music.iter().find(|s| s.name == name)
    }
    /// The file of a fighter's face, and where in it.
    pub fn face(&self, fighter: usize) -> Option<(&str, [u32; 4])> {
        let i = FACES.iter().position(|f| *f == fighter)?;
        Some((self.picture(FACE)?, [(i % COLUMNS) as u32 * 48, (i / COLUMNS) as u32 * 32, 48, 32]))
    }
    /// That of the picture an arena is chosen by.
    pub fn card(&self, arena: &Arena) -> Option<(&str, [u32; 4])> {
        let (name, top) = arena.card()?;
        Some((self.picture(&name)?, [0, top, 256, 128]))
    }
    fn picture(&self, name: &str) -> Option<&str> {
        Some(&self.pictures.iter().find(|p| p.name == name)?.file)
    }
}
impl Arena {
    /// The number of the place; both times of day have the same.
    fn number(&self) -> usize {
        self.id.get(2..4).and_then(|n| n.parse().ok()).unwrap_or(1)
    }
    /// Both times of day share it, and the later places have none of their own.
    fn song(&self) -> String {
        format!("Stage{:02}", (self.number() - 1) % 16 + 1)
    }
    /// The name of the picture and where it begins; the later places have none.
    fn card(&self) -> Option<(String, u32)> {
        let n = self.number();
        (n <= 16).then(|| (format!("m_sta0{:02x}", n + 7), if self.id.ends_with('b') { 128 } else { 0 }))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pick {
    id: usize,
    costume: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Menu,
    Select(usize),
    Stage,
    Gallery,
    Battle,
    Clear,
    /// The setup and the choice of a match of up to four.
    Party,
}
struct Session {
    page: Page,
    cursor: usize,
    picks: [Pick; 2],
    arena: usize,
    bout: usize,
    game: Option<Fight>,
    party: Party,
    time: u32,
    clip: usize,
    paused: bool,
    yaw: f32,
    zoom: f32,
    track: Option<String>,
}
/// An arena's name; the time of day is a part of it.
pub fn place(id: &str) -> String {
    const NAMES: [&str; 16] = [
        "WAR MEMORIAL",
        "TOWER FESTIVAL",
        "TEMPLE OF RUINS",
        "FLEUR-DE-LIS",
        "CATACOMB",
        "KYOKUGEN DOJO",
        "HUNTING CAVE",
        "SACRED GARDEN",
        "GRAND MOSQUE",
        "DRAGON'S LAIR",
        "NEOGEO LAND",
        "CYBER SPACE",
        "EMPEROR'S COURT",
        "MIZUKI",
        "INFERNAL GATE",
        "ESAKA",
    ];
    let n: usize = id.get(2..4).and_then(|n| n.parse().ok()).unwrap_or(0);
    let name = NAMES.get(n.wrapping_sub(1)).map_or_else(|| format!("STAGE {n}"), |n| (*n).to_owned());
    if id.ends_with('b') { format!("{name}  2") } else { name }
}
fn cycle(n: usize, delta: isize, len: usize) -> usize {
    (n as isize + delta).rem_euclid(len as isize) as usize
}
impl Session {
    fn new(arenas: usize) -> Self {
        Self {
            page: Page::Menu,
            cursor: 0,
            picks: [Pick { id: 0, costume: 0 }, Pick { id: 11, costume: 0 }],
            arena: 0,
            bout: 0,
            game: None,
            party: Party::new(arenas),
            time: 0,
            clip: 0,
            paused: false,
            yaw: 0.34,
            zoom: 4.2,
            track: None,
        }
    }
}
/// A sound as the scripts name it: of a fighter's sets, or from 0x8000 on of the common ones.
pub(crate) fn sound(who: usize, id: u16) -> String {
    let bank = if id < 0x8000 { format!("pl{who:02x}") } else { "com".into() };
    format!("kofmi2/sounds/{bank}_{id:04x}.flac")
}
fn cue(&(who, id, volume): &fight::Cue) {
    let path = format!("assets/{}", sound(who, id));
    // the first of each set is silence, and some the English bank leaves empty
    if sdk::file_size(&path).is_some() {
        let volume = volume * 0.6;
        sdk::sound_file(sdk::SoundFile { path: &path, volume, speed: 1., voice: None, loop_at: None });
    }
}

impl Session {
    fn crowd(&self) -> bool {
        self.game.as_ref().is_some_and(|f| f.mode == Mode::Party)
    }
    /// The arena of the match.
    fn stage(&self) -> usize {
        if self.crowd() { self.party.setup.arena } else { self.arena }
    }
    /// Who plays at place `i`.
    fn pick(&self, i: usize) -> Pick {
        if self.crowd() { self.party.picks[i] } else { self.picks[i] }
    }
    fn go(&mut self, page: Page) {
        self.page = page;
        self.time = 0;
        self.paused = false;
        if page != Page::Battle {
            self.game = None;
            sdk::share_keyboard(false);
        }
        sdk::duck(false);
        sdk::release_keys();
        sdk::touch_menu(false);
    }
    fn music(&mut self, data: &Catalog) {
        let name = match self.page {
            Page::Menu => "MainMenu".into(),
            Page::Select(_) | Page::Party => "PlayerSelect".into(),
            Page::Clear => "EndingTypeA".into(),
            _ => data.arenas[self.stage()].song(),
        };
        if self.track.as_ref() == Some(&name) {
            return;
        }
        // shortcut: the engine repeats from the end of the file, not from the disc's own mark a little before it
        let song = data.music.iter().find(|s| s.name == name);
        let path = song.map(|s| format!("assets/{}", s.file));
        let loop_at = song.and_then(|s| s.repeat).map_or(0., |r| r[0]);
        sdk::music_file(path.as_deref().map(|path| MusicFile { path, gain: 0.42, looped: true, start: 0., loop_at }));
        self.track = Some(name);
    }
    fn start(&mut self, data: &Catalog, mode: Mode) {
        if mode == Mode::Arcade {
            // everybody else in turn, Jivatma at the end
            let (hero, boss) = (self.picks[0].id, if self.picks[0].id == 24 { 29 } else { 24 });
            let others = (1..data.fighters.len()).map(|i| (hero + 7 * i) % data.fighters.len()).filter(|&i| i != boss);
            let id = others.take(LADDER - 1).nth(self.bout).unwrap_or(boss);
            self.picks[1] = Pick { id, costume: 0 };
            self.arena = (hero + self.bout * 5) % data.arenas.len();
        }
        if self.picks[0] == self.picks[1] {
            self.picks[1].costume ^= 1;
        }
        self.game = Some(Fight::new(&data.fighters, mode, self.picks.map(|p| p.id)));
        sdk::share_keyboard(mode == Mode::Versus);
        self.go(Page::Battle);
    }
    fn begin_party(&mut self, data: &Catalog) {
        let s = self.party.setup;
        let ids: Vec<_> = self.party.picks[..s.fighters].iter().map(|p| p.id).collect();
        let mut fight = Fight::among(&data.fighters, Mode::Party, &ids, s.rule == Rule::Teams);
        (fight.humans, fight.seed) = (s.humans, s.seed);
        self.go(Page::Battle);
        self.game = Some(fight);
        sdk::share_keyboard(!self.party.online() && s.humans > 1);
    }
    /// The pages before a match of up to four, and the match itself, whose pads may come from other computers.
    fn party(&mut self, data: &Catalog, input: &Input) {
        self.time = self.time.wrapping_add(1);
        let Some(f) = &self.game else {
            match self.party.tick(input) {
                News::None => {
                    sdk::share_keyboard(!self.party.online() && self.party.setup.humans > 1);
                }
                News::Begin => self.begin_party(data),
                News::Leave => self.go(Page::Menu),
            }
            return;
        };
        let over = matches!(f.phase, fight::Phase::Result(n) if n >= 45) && f.finished();
        if let Some(input) = self.party.match_input(input, (f.hash(), over)) {
            self.battle(data, &input);
        }
        if self.party.phase == party::Phase::Setup && self.page == Page::Battle {
            self.go(Page::Party);
        }
    }
    fn tick(&mut self, data: &Catalog, input: &Input) {
        if self.page == Page::Party || self.crowd() {
            self.party(data, input);
        } else if self.game.is_some() {
            self.battle(data, input);
        } else {
            self.pages(data, input);
        }
        self.music(data);
    }
    fn battle(&mut self, data: &Catalog, input: &Input) {
        if let Some(f) = self.game.as_mut() {
            let was = f.paused;
            let event = f.tick(&data.fighters, input);
            f.cues.iter().for_each(cue);
            if was != f.paused {
                sdk::duck(f.paused);
                sdk::release_keys();
            }
            let mode = f.mode;
            match event {
                Event::Leave if mode == Mode::Party => {
                    self.party.close("");
                    self.go(Page::Party);
                }
                Event::Leave => self.go(Page::Menu),
                Event::Continue if mode == Mode::Party => {
                    self.party.select();
                    self.go(Page::Party);
                }
                Event::Continue => {
                    if mode == Mode::Arcade && f.wins[0] == 2 {
                        self.bout += 1;
                    }
                    if self.bout == LADDER {
                        self.go(Page::Clear);
                    } else {
                        self.start(data, mode);
                    }
                }
                // in a room the only pad here is the first
                Event::Hit(who) if self.crowd() && self.party.online() => {
                    if who == self.party.seat {
                        sdk::rumble(0, 0.35, 0.35);
                    }
                }
                Event::Hit(who) => sdk::rumble(who as u8, 0.35, 0.35),
                Event::Finish(_) | Event::None => {}
            }
        }
    }
    fn pages(&mut self, data: &Catalog, input: &Input) {
        if self.page == Page::Gallery {
            let held = |b| f32::from(u8::from(input.pads.iter().any(|p| p & b != 0)));
            self.yaw += (held(button::RIGHT) - held(button::LEFT)) * 0.045;
            self.zoom = (self.zoom + (held(button::DOWN) - held(button::UP)) * 0.06).clamp(1.6, 9.);
            self.paused |= input.blurred;
        }
        if !self.paused {
            self.time = self.time.wrapping_add(1);
        }
        if let Some(&(_, key)) = input.keys.first() {
            self.press(data, key);
        } else if self.page == Page::Menu && self.time > IDLE {
            self.start(data, Mode::Demo);
        }
    }
    fn press(&mut self, data: &Catalog, key: Key) {
        let delta = if matches!(key, Key::Up | Key::Left | Key::Button(0)) { -1 } else { 1 };
        let confirm = matches!(key, Key::Start | Key::Button(2 | 3));
        match self.page {
            Page::Menu => match key {
                Key::Up | Key::Down | Key::Left | Key::Right => {
                    self.cursor = cycle(self.cursor, delta, MENU.len());
                    self.time = 0;
                }
                Key::Back => sdk::exit(""),
                _ if confirm => {
                    self.bout = 0;
                    if let Line::Many(way, rule) = MENU[self.cursor] {
                        self.party.open(way, rule);
                        self.go(Page::Party);
                    } else {
                        self.go(Page::Select(0));
                    }
                }
                _ => {}
            },
            Page::Select(side) => match key {
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    let step = if matches!(key, Key::Up | Key::Down) { COLUMNS as isize } else { 1 };
                    let at = FACES.iter().position(|&f| f == self.picks[side].id).unwrap_or(0);
                    self.picks[side] = Pick { id: FACES[cycle(at, delta * step, FACES.len())], costume: 0 };
                    self.time = 0;
                }
                Key::Button(0 | 1) => {
                    self.picks[side].costume ^= 1;
                    self.time = 0;
                }
                Key::Back => self.go(if side == 0 { Page::Menu } else { Page::Select(0) }),
                _ if confirm => match (MENU[self.cursor], side) {
                    (Line::Gallery, _) => {
                        self.clip = 0;
                        self.go(Page::Gallery);
                    }
                    (Line::One(Mode::Arcade), _) => self.start(data, Mode::Arcade),
                    (_, 0) => self.go(Page::Select(1)),
                    _ => self.go(Page::Stage),
                },
                _ => {}
            },
            Page::Stage => match key {
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    self.arena = cycle(self.arena, delta, data.arenas.len())
                }
                Key::Back | Key::Button(0 | 1) => self.go(Page::Select(1)),
                _ if confirm => {
                    if let Line::One(mode) = MENU[self.cursor] {
                        self.start(data, mode);
                    }
                }
                _ => {}
            },
            Page::Gallery => match key {
                Key::Back | Key::Start => self.go(Page::Select(0)),
                Key::Button(0 | 1) => {
                    let stride = if self.paused { 10 } else { 1 };
                    self.clip = cycle(self.clip, delta * stride, data.model(self.picks[0]).clips.len());
                    self.time = 0;
                }
                Key::Button(2) => self.paused = !self.paused,
                Key::Button(3) => self.arena = cycle(self.arena, 1, data.arenas.len()),
                _ => {}
            },
            Page::Clear => self.go(Page::Menu),
            Page::Battle | Page::Party => {}
        }
    }
}

struct Player {
    data: Catalog,
    session: Session,
    view: view::View,
}
impl Player {
    fn open() -> Result<Self> {
        let mut data = Catalog::load()?;
        data.art = view::pictures(&data)?;
        let mut session = Session::new(data.arenas.len());
        session.go(Page::Menu);
        // `--demo A,B,ARENA`: a match of the computer's at once, for a look at two fighters
        if let Some(n) = sdk::args().iter().skip_while(|a| *a != "--demo").nth(1) {
            let n: Vec<usize> = n.split(',').filter_map(|n| n.parse().ok()).collect();
            let [a, b, arena] = n[..] else { bail!("--demo takes three numbers") };
            ensure!(a.max(b) < data.fighters.len() && arena < data.arenas.len(), "--demo: no such fighter or arena");
            (session.picks, session.arena) = ([a, b].map(|id| Pick { id, costume: 0 }), arena);
            session.start(&data, Mode::Demo);
        }
        session.music(&data);
        Ok(Self { data, session, view: Default::default() })
    }
    fn draw(&mut self, size: [f32; 2]) -> Result<()> {
        let scene = self.view.draw(&self.data, &self.session, size[0] / size[1].max(1.))?;
        sdk::draw(ui::draw(&self.data, &self.session, &scene, size));
        Ok(())
    }
}
struct App(Option<Player>);
const TITLE: &str = "The King of Fighters: Maximum Impact 2";
impl Game for App {
    fn new() -> Self {
        match Player::open() {
            Ok(g) => Self(Some(g)),
            Err(e) => {
                sdk::exit(&format!("{TITLE}: {e:#}"));
                Self(None)
            }
        }
    }
    fn tick(&mut self, input: &Input) {
        if let Some(p) = &mut self.0 {
            p.session.tick(&p.data, input);
        }
    }
    fn draw(&mut self, size: [f32; 2]) {
        if let Some(p) = &mut self.0
            && let Err(e) = p.draw(size)
        {
            sdk::exit(&format!("{TITLE}: {e:#}"));
            self.0 = None;
        }
    }
}
#[cfg(feature = "game")]
sdk::game!(App);

#[cfg(test)]
mod tests;
