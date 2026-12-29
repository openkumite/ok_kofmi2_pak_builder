//! The fight's bars and the menus, put together from the disc's pictures. The disc's screen is 640 x 448; here it is as
//! high and as wide as the window is, with the left and the right half at the window's sides.
use crate::{
    COLUMNS, Catalog, FACES, Page, Session,
    fight::{CLOCK, Fight, Mode, Note, POWER, Phase, STOCK},
    party::{self, Party, Row as Entry, Rule, Way},
};
use glam::{Vec2, Vec3};
use kumite_sdk::{Align, Draw, Row, scene::Scene};
use std::collections::HashMap;

type Color = [u8; 4];
type Rect = [f32; 4];
const WHITE: Color = [255; 4];
const GREY: Color = [170, 172, 180, 255];
const GOLD: Color = [255, 193, 69, 255];
const DARK: Color = [5, 6, 10, 200];
/// Of the four places.
const SEATS: [Color; 4] = [[255, 130, 40, 255], [70, 165, 255, 255], [110, 230, 100, 255], [255, 120, 200, 255]];
const HIGH: f32 = 448.;

/// The pictures by name: the texture and its size.
pub type Art = HashMap<String, (u32, [f32; 2])>;

/// The menu's lines: the picture, its line there, and how wide.
const LINES: [(&str, f32, f32); 8] = [
    ("m_main004", 0., 144.),
    ("m_main005", 5., 192.),
    ("m_main005", 7., 192.),
    ("m_main006", 0., 224.),
    ("m_main006", 1., 224.),
    ("m_main004", 2., 240.),
    ("m_main004", 1., 240.),
    ("m_main004", 5., 208.),
];

/// Where a fighter's name is: the picture's last letter, and the rectangle.
fn plate(id: usize) -> (char, Rect) {
    const SEVEN: [usize; 8] = [0, 3, 4, 6, 8, 9, 10, 11];
    const EIGHT: [usize; 8] = [13, 15, 36, 5, 27, 35, 16, 17];
    const NINE: [usize; 8] = [18, 20, 23, 26, 28, 29, 30, 34];
    for (sheet, list) in [('7', SEVEN), ('8', EIGHT), ('9', NINE)] {
        if let Some(i) = list.iter().position(|&f| f == id) {
            return (sheet, [0., 32. * i as f32, 160., 32.]);
        }
    }
    let at = match id {
        1 => [0., 0., 128., 32.],
        37 => [128., 0., 128., 32.],
        7 => [0., 32., 128., 32.],
        24 => [128., 32., 128., 32.],
        12 => [0., 64., 128., 32.],
        25 => [128., 64., 128., 32.],
        14 => [0., 96., 128., 32.],
        19 => [0., 128., 128., 32.],
        22 => [128., 128., 128., 32.],
        32 => [0., 160., 160., 32.],
        2 => [160., 160., 96., 32.],
        33 => [0., 192., 160., 32.],
        31 => [160., 192., 96., 32.],
        21 => [0., 224., 160., 32.],
        _ => [160., 224., 96., 32.],
    };
    ('a', at)
}

struct Screen<'a> {
    out: Vec<Draw>,
    art: &'a Art,
    scale: f32,
    /// The window's width in the disc's points.
    wide: f32,
}
impl Screen<'_> {
    fn rect(&self, r: Rect) -> Rect {
        r.map(|x| x * self.scale)
    }
    fn fill(&mut self, r: Rect, color: Color) {
        self.out.push(Draw::Rect { at: self.rect(r), round: 0., color });
    }
    fn part(&self, name: &str, [x, y, w, h]: Rect) -> Option<(u32, Rect)> {
        let &(id, [a, b]) = self.art.get(name)?;
        Some((id, [x / a, y / b, w / a, h / b]))
    }
    /// The part `from` of a picture, in points, at `at`.
    fn draw(&mut self, name: &str, from: Rect, at: Rect, tint: Color) {
        if let Some((texture, from)) = self.part(name, from) {
            self.out.push(Draw::Image { texture, at: self.rect(at), from, tint });
        }
    }
    fn piece(&mut self, name: &str, from: Rect, x: f32, y: f32) {
        self.draw(name, from, [x, y, from[2], from[3]], WHITE);
    }
    /// Pictures on black add their light.
    fn glow(&mut self, name: &str, from: Rect, at: Rect, strength: f32) {
        if let Some((texture, from)) = self.part(name, from) {
            let tint = [(strength.clamp(0., 1.) * 255.) as u8; 3];
            self.out.push(Draw::Light { texture, at: self.rect(at), from, tint });
        }
    }
    /// The same as `draw`, left and right changed.
    fn mirrored(&mut self, name: &str, from: Rect, at: Rect, tint: Color) {
        if let Some((texture, from)) = self.part(name, from) {
            let [x, y, w, h] = self.rect(at);
            let corners = [[x + w, y], [x, y], [x, y + h], [x + w, y + h]];
            self.out.push(Draw::Quad { texture, corners, from, tint });
        }
    }
    /// Parts of pictures side by side, as one, around the middle `x`.
    fn words(&mut self, list: &[(&str, Rect)], x: f32, y: f32, size: f32) {
        let mut at = x - list.iter().map(|p| p.1[2]).sum::<f32>() * size * 0.5;
        for &(name, from) in list {
            self.draw(name, from, [at, y, from[2] * size, from[3] * size], WHITE);
            at += from[2] * size;
        }
    }
    fn text(&mut self, x: f32, y: f32, size: f32, align: Align, color: Color, text: impl Into<String>) {
        self.out.push(Draw::Text {
            text: text.into(),
            at: [x * self.scale, y * self.scale],
            size: size * self.scale,
            align,
            row: Row::Middle,
            mono: false,
            color,
        });
    }
    /// A fighter's name in the width `w`: from `x` on, or up to it.
    fn name(&mut self, id: usize, x: f32, y: f32, size: f32, right: bool) {
        let (sheet, from) = plate(id);
        let w = from[2] * size;
        let sheet = if sheet == 'a' { "m_chr00a".into() } else { format!("m_chr00{sheet}") };
        self.draw(&sheet, from, [if right { x - w } else { x }, y, w, from[3] * size], WHITE);
    }

    /// The steel wall behind the menus, drifting slowly.
    fn wall(&mut self, time: u32) {
        let shift = time as f32 * 0.2 % 256.;
        let mut x = -shift;
        while x < self.wide {
            for y in [0., 256.] {
                self.piece("back001", [0., 0., 256., 256.], x, y);
            }
            x += 256.;
        }
        self.fill([0., 0., self.wide, HIGH], [6, 14, 40, 120]);
    }
    /// The chrome over the top with the title, and the line of buttons at the bottom.
    /// `start`: where the title's pictures begin; their words stand at different places in them.
    fn frame(&mut self, start: f32, title: &[(&str, Rect)], back: bool) {
        let w = self.wide;
        self.fill([0., 0., w, 30.], [5, 6, 10, 190]);
        let mut x = 0.;
        while x < w {
            self.piece("m_main001", [0., 0., 256., 32.], x, 0.);
            x += 256.;
        }
        let window = w - 330.;
        // the netting repeats, the steel below it does not
        let mut x = window - 32.;
        while x > -32. {
            self.piece("m_main001", [0., 96., 32., 64.], x, 20.);
            x -= 32.;
        }
        self.piece("m_main001", [0., 32., 256., 64.], window, 20.);
        self.draw("m_main001", [2., 160., 12., 32.], [window + 256., 20., 80., 32.], WHITE);
        let mut x = start;
        for &(name, from) in title {
            self.piece(name, from, x, 16.);
            x += from[2];
        }
        self.fill([0., 412., w, 36.], [5, 6, 10, 190]);
        self.draw("m_main001", [2., 160., 12., 30.], [0., 398., w, 16.], WHITE);
        let x = w * 0.5 - if back { 208. } else { 144. };
        self.piece("m_main002", [0., 64., 256., 32.], x - 24., 415.);
        self.piece("m_main002", [0., 96., if back { 256. } else { 80. }, 32.], x + 232., 415.);
    }
    fn menu(&mut self, g: &Session) {
        self.wall(g.time);
        let w = self.wide;
        self.glow("demo_logo", [0., 0., 256., 256.], [w - 400., 120., 370., 200.], 1.);
        self.frame(-56., &[("m_main002", [0., 0., 256., 32.]), ("m_main002", [0., 32., 96., 32.])], false);
        let beat = 0.8 + 0.2 * (g.time as f32 * 0.1).sin();
        for (i, &(name, line, wide)) in LINES.iter().enumerate() {
            let on = i == g.cursor;
            let y = 88. + 38.5 * i as f32;
            let end = if on { 316. } else { 292. };
            // a plate from the window's side, with its hook at the end
            self.draw("m_main001", [40., 96., 24., 32.], [0., y, end - 160., 36.], WHITE);
            self.draw("m_main001", [32., 96., 160., 32.], [end - 160., y, 160., 36.], WHITE);
            let blue = name == "m_main004";
            if on {
                let from = if blue { [0., 64., 160., 48.] } else { [160., 64., 96., 32.] };
                self.glow("m_main003", from, [10., y - 4., end - 60., 44.], beat);
            }
            let at = [150. - wide * 0.5, y + 2., wide, 32.];
            let from = [0., 32. * line, wide, 32.];
            if on {
                self.glow(&format!("{name}a"), from, at, 1.);
            } else {
                self.draw(name, from, at, WHITE);
            }
        }
    }
    fn select(&mut self, g: &Session, side: usize) {
        let title = [("m_chr003", [0., 0., 256., 32.]), ("m_chr003", [0., 32., 160., 32.])];
        self.frame(-56., &title, false);
        let who = g.picks[side];
        let left = if side == 0 { 28. } else { self.wide - 28. - COLUMNS as f32 * 62. };
        for (i, &id) in FACES.iter().enumerate() {
            let (column, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            let at = [left + column * 62., 86. + row * 38.5, 60., 37.];
            let on = id == who.id;
            // cells of 48 x 32
            self.draw("m_chr004", [column * 48., row * 32., 48., 32.], at, if on { WHITE } else { GREY });
            if on {
                let color = if side == 0 { [255, 120, 30, 255] } else { [40, 150, 255, 255] };
                self.out.push(Draw::Frame { at: self.rect(at), width: 2.5 * self.scale, color, round: 0. });
            }
        }
        let middle = if side == 0 { self.wide - 190. } else { 190. };
        let cpu = side == 1 && crate::MENU[g.cursor] != crate::Line::One(Mode::Versus);
        let tag = if cpu { [192., 32.] } else { [224., 32. + 16. * side as f32] };
        self.draw("m_chr003", [tag[0], tag[1], 32., 16.], [middle - 100., 330., 48., 24.], WHITE);
        let (_, from) = plate(who.id);
        self.name(who.id, middle - from[2] * 0.6, 350., 1.2, false);
        for k in 0..2 {
            let x = middle - 84. + 88. * k as f32;
            if who.costume == k {
                self.glow("m_chr006a", [80. * k as f32, 64., 80., 32.], [x, 384., 80., 32.], 1.);
            } else {
                self.piece("m_chr002", [48., 64. + 32. * k as f32, 80., 32.], x, 384.);
            }
        }
    }
    /// The stage itself is behind; its name, and all of them to choose from.
    fn stage(&mut self, data: &Catalog, g: &Session) {
        let w = self.wide;
        self.frame(-56., &[("m_sta003", [0., 0., 256., 32.]), ("m_sta003", [0., 32., 96., 32.])], true);
        let id = &data.arenas[g.arena].id;
        let n: usize = id.get(2..4).and_then(|n| n.parse().ok()).unwrap_or(0);
        self.fill([0., 330., w, 68.], [5, 6, 10, 170]);
        if (1..=16).contains(&n) {
            let (sheet, line) = if n <= 8 { ("m_sta006", n - 1) } else { ("m_sta007", n - 9) };
            // two of them share their line with other words
            let wide = if n == 14 || n == 16 { 128. } else { 256. };
            self.words(&[(sheet, [0., 32. * line as f32, wide, 32.])], w * 0.5, 346., 1.2);
            let picture = format!("m_sta0{:02x}", n + 7);
            let half = if id.ends_with('b') { 128. } else { 0. };
            self.fill([w - 238., 98., 218., 111.], [200, 204, 214, 255]);
            self.draw(&picture, [0., half, 256., 128.], [w - 235., 101., 212., 105.], WHITE);
        } else {
            self.words(&[("m_sta007", [128., 160., 128., 32.])], w * 0.5, 346., 1.2);
        }
        for (x, from) in [(w * 0.5 - 200., 128.), (w * 0.5 + 168., 160.)] {
            self.piece("m_sta003", [from, 32., 32., 32.], x, 349.);
        }
    }

    fn party(&mut self, g: &Session, data: &Catalog) {
        let p = &g.party;
        self.wall(g.time);
        let title = if p.online() {
            ("m_main004", [0., 64., 240., 32.])
        } else {
            match p.setup.rule {
                Rule::Free => ("m_main006", [0., 0., 224., 32.]),
                Rule::Teams => ("m_main006", [0., 32., 224., 32.]),
                Rule::Duel => ("m_main005", [0., 224., 192., 32.]),
            }
        };
        self.frame(-14., &[title], false);
        match p.phase {
            party::Phase::Select | party::Phase::Battle => self.seats(p),
            party::Phase::Waiting => {
                let x = self.wide * 0.5;
                self.fill([x - 190., 120., 380., 200.], DARK);
                self.text(x, 156., 36., Align::Center, GOLD, format!("ROOM  {}", p.code()));
                let here = format!("{} of {} players are here", p.connected.max(1), p.setup.humans);
                self.text(x, 204., 20., Align::Center, WHITE, here);
                self.text(x, 246., 15., Align::Center, GREY, p.server());
                self.text(x, 290., 15., Align::Center, WHITE, "SELECT   leave");
            }
            party::Phase::Setup => self.setup(p, data),
        }
    }
    fn setup(&mut self, p: &Party, data: &Catalog) {
        let x = self.wide * 0.5;
        let s = &p.setup;
        for (i, row) in p.rows().iter().enumerate() {
            let y = 90. + 36. * i as f32;
            let on = i == p.row;
            self.fill([x - 240., y, 480., 33.], DARK);
            if on {
                self.glow("m_main003", [160., 64., 96., 32.], [x - 240., y, 480., 33.], 0.8);
                self.fill([x - 240., y, 4., 33.], GOLD);
            }
            let (name, value) = match row {
                Entry::Way => ("PLAY ON", ["THIS DEVICE", "HOST A ROOM", "JOIN A ROOM"][p.way as usize].to_owned()),
                Entry::Rule => ("MODE", s.rule.label().to_owned()),
                Entry::Fighters => ("FIGHTERS", s.fighters.to_string()),
                Entry::Players if p.way == Way::Join => ("PLAYERS", format!("{} IN THE ROOM", s.humans)),
                Entry::Players => {
                    let cpu = s.fighters - s.humans;
                    let rest = if cpu > 0 { format!("  +  {cpu} CPU") } else { String::new() };
                    ("PLAYERS", format!("{}{rest}", s.humans))
                }
                Entry::Arena => ("STAGE", crate::place(&data.arenas[s.arena].id)),
                Entry::Code => ("ROOM CODE", p.code()),
                Entry::Server => ("SERVER", p.server()),
                Entry::Play => (["CHOOSE FIGHTERS", "OPEN THE ROOM", "JOIN THE ROOM"][p.way as usize], String::new()),
            };
            self.text(x - 224., y + 17., 17., Align::Left, if on { GOLD } else { GREY }, name);
            if !matches!(row, Entry::Code | Entry::Server) {
                self.text(x - 42., y + 17., 17., Align::Left, WHITE, value);
                continue;
            }
            // each letter apart: the digit being changed is marked
            let long = value.chars().count().saturating_sub(26);
            for (n, c) in value.chars().skip(long).enumerate() {
                let at = x - 36. + 10.4 * n as f32;
                let mark = on && p.caret() == Some(n);
                if mark {
                    self.fill([at - 6., y + 3., 12., 27.], GOLD);
                }
                self.text(at, y + 17., 17., Align::Center, if mark { [10, 10, 14, 255] } else { WHITE }, c);
            }
        }
        let (hint, color) = if !p.note.is_empty() {
            (p.note.chars().take(70).collect(), GOLD)
        } else if p.digit.is_some() {
            ("left, right  digit      up, down  change      \u{d7}  done".to_owned(), WHITE)
        } else {
            ("up, down  move      left, right  change      \u{d7}  confirm      SELECT  back".to_owned(), WHITE)
        };
        self.text(x, 389., 14., Align::Center, color, hint);
    }
    fn seats(&mut self, p: &Party) {
        let s = &p.setup;
        let left = 28.;
        for (i, &id) in FACES.iter().enumerate() {
            let (column, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
            let at = [left + column * 62., 84. + row * 36.5, 60., 35.];
            let who: Vec<_> = (0..s.fighters).filter(|&k| p.picks[k].id == id).collect();
            let tint = if who.is_empty() { GREY } else { WHITE };
            self.draw("m_chr004", [column * 48., row * 32., 48., 32.], at, tint);
            // one frame within the other when several take the same
            for (n, k) in who.into_iter().enumerate() {
                let d = 3. * n as f32;
                let r = self.rect([at[0] + d, at[1] + d, at[2] - 2. * d, at[3] - 2. * d]);
                self.out.push(Draw::Frame { at: r, width: 2.5 * self.scale, color: SEATS[k], round: 0. });
            }
        }
        let x = left + COLUMNS as f32 * 62. + 14.;
        let w = self.wide - x - 20.;
        for i in 0..s.fighters {
            let y = 84. + 73. * i as f32;
            let (pick, color) = (p.picks[i], SEATS[i]);
            self.fill([x, y, w, 70.], DARK);
            self.fill([x, y, 5., 70.], if s.rule == Rule::Teams { SEATS[i % 2] } else { color });
            if let Some(k) = FACES.iter().position(|&f| f == pick.id) {
                let from = [(k % COLUMNS) as f32 * 48., (k / COLUMNS) as f32 * 32., 48., 32.];
                self.draw("m_chr004", from, [x + 12., y + 6., 90., 60.], WHITE);
            }
            self.text(x + 112., y + 14., 16., Align::Left, color, seat(p, s.humans, i));
            self.name(pick.id, x + 106., y + 20., 0.8, false);
            let costume = ["NORMAL", "ANOTHER"][pick.costume];
            let state = if p.ready[i] { ("READY", GOLD) } else { (costume, GREY) };
            self.text(x + 112., y + 58., 14., Align::Left, state.1, state.0);
            if s.rule == Rule::Teams {
                self.text(x + w - 10., y + 14., 13., Align::Right, SEATS[i % 2], ["TEAM 1", "TEAM 2"][i % 2]);
            }
        }
        // the disc's own buttons
        let help: [(Option<f32>, &str, f32); 4] = [
            (None, "\u{d7}  ready", 70.),
            (Some(99.), "costume, or not ready", 170.),
            (Some(78.), "other CPU", 100.),
            (None, "SELECT  back", 80.),
        ];
        let shown = help.iter().enumerate().filter(|&(i, _)| i != 2 || s.humans < s.fighters);
        let mut at = self.wide * 0.5 - shown.clone().map(|(_, h)| h.2).sum::<f32>() * 0.5;
        for (_, &(icon, text, wide)) in shown {
            let mut x = at;
            if let Some(u) = icon {
                self.draw("m_chr003", [u, 100., 20., 22.], [x, 378., 17., 18.], WHITE);
                x += 21.;
            }
            self.text(x, 387., 13., Align::Left, WHITE, text);
            at += wide;
        }
    }

    /// The state of three or four: two on each side of the clock, partners together.
    fn crowd(&mut self, party: &Party, f: &Fight) {
        let half = self.wide * 0.5;
        let long = half - 96.;
        self.piece("g_meter000", [0., 64., 160., 48.], half - 80., 12.);
        self.clock(f, 18.);
        for (i, p) in f.players.iter().enumerate() {
            let (right, line) = if f.teams { (i % 2 == 1, i / 2) } else { (i >= 2, i % 2) };
            let y = 8. + 41. * line as f32;
            let x = if right { self.wide - long - 8. } else { 8. };
            let color = SEATS[i];
            self.fill([x, y, long, 38.], DARK);
            self.fill([x, y, 4., 38.], if f.teams { SEATS[i % 2] } else { color });
            let (life, bar) = (f32::from(p.life), long - 16.);
            self.draw("g_meter000", [114., 4., 12., 17.], [x + 10., y + 1., bar, 17.], WHITE);
            let part = |hp: u16| (bar - 4.) * f32::from(hp) / life;
            let from = [20., 10., 60., 6.];
            self.draw("g_meter003", from, [x + 12., y + 5., part(p.shown), 9.], [200, 30, 24, 255]);
            let tint = if p.hp * 4 < p.life { [255, 96, 32, 255] } else { [250, 214, 40, 255] };
            self.draw("g_meter003", from, [x + 12., y + 5., part(p.hp), 9.], tint);
            self.text(x + 12., y + 28., 13., Align::Left, color, seat(party, f.humans, i));
            self.name(p.fighter, x + 42., y + 17., 0.62, false);
            for k in 0..2 {
                let at = [x + long - 26. - 20. * k as f32, y + 18., 24., 16.];
                self.draw("g_meter000", [160., 96., 48., 32.], at, WHITE);
                if f.wins[f.side(i)] > k {
                    self.glow("g_meter001", [0., 0., 48., 32.], at, 0.9);
                }
            }
            if p.alive() {
                // the stocks of power
                for k in 0..POWER / STOCK {
                    let full = f32::from(p.power.saturating_sub(k * STOCK).min(STOCK)) / f32::from(STOCK);
                    let at = x + long - 108. + 20. * f32::from(k);
                    self.fill([at, y + 25., 18., 6.], [40, 44, 56, 255]);
                    let tint = if full >= 1. { GOLD } else { [40, 150, 255, 255] };
                    self.fill([at, y + 25., 18. * full, 6.], tint);
                }
            } else {
                self.text(x + long - 52., y + 28., 13., Align::Right, GOLD, "K.O.");
            }
        }
    }
    /// Who is who, over their heads.
    fn tags(&mut self, scene: &Scene, party: &Party, f: &Fight, size: [f32; 2]) {
        for (i, p) in f.players.iter().enumerate().filter(|(_, p)| p.alive()) {
            let head = if p.action == crate::fight::Action::Down { 0.7 } else { 2.05 };
            let Some(c) = project(scene, Vec3::new(p.pos.x, p.height + head, p.pos.y), size) else { continue };
            let d = 5. * self.scale;
            self.out.push(Draw::Polygon {
                corners: vec![[c.x - d, c.y - d], [c.x + d, c.y - d], [c.x, c.y + d * 0.6]],
                color: SEATS[i],
            });
            let [x, y] = [c.x / self.scale, c.y / self.scale - 13.];
            let text = seat(party, f.humans, i);
            let w = text.len() as f32 * 8. + 8.;
            self.fill([x - w * 0.5, y - 8., w, 15.], [5, 6, 10, 150]);
            self.text(x, y, 12., Align::Center, SEATS[i], text);
            if p.combo > 1 {
                self.text(x, y - 18., 17., Align::Center, GOLD, format!("{} HITS", p.combo));
            }
        }
    }
    /// The time in the oval.
    fn clock(&mut self, f: &Fight, y: f32) {
        let left = f.time.min(CLOCK).div_ceil(60);
        for (k, d) in [left / 10, left % 10].into_iter().enumerate() {
            let from =
                if d < 8 { [16. * f32::from(d), 48., 16., 32.] } else { [16. * f32::from(d - 8), 80., 16., 32.] };
            self.piece("g_meter003", from, self.wide * 0.5 - 16. + 16. * k as f32, y + 3.);
        }
    }

    /// `f`: how full a bar is that runs from the window's side to its middle, and empties to the middle.
    fn life(&mut self, side: usize, f: f32, tint: Color) {
        const Y: f32 = 18.;
        let long = self.wide * 0.5 - 80.;
        let from = long * (1. - f.clamp(0., 1.));
        // the last 112 points have the bend, what is before them is drawn as long as it must be
        for (a, b, u, v) in [(0., long - 112., 8., 120.), (long - 112., long, 128., 240.)] {
            let start = f32::max(a, from);
            if start < b {
                let at = u + (start - a) / (b - a) * (v - u);
                let src = [at, 0., v - at, 32.];
                if side == 0 {
                    self.draw("g_meter003", src, [start, Y, b - start, 32.], tint);
                } else {
                    self.mirrored("g_meter003", src, [self.wide - b, Y, b - start, 32.], tint);
                }
            }
        }
    }
    fn bars(&mut self, f: &Fight, time: u32) {
        const Y: f32 = 18.;
        let w = self.wide;
        let half = w * 0.5;
        // life: the channel, high at the window's side and low at the clock
        let bend = half - 80. - 176.;
        self.draw("g_meter000", [114., 0., 12., 32.], [0., Y, bend, 32.], WHITE);
        self.piece("g_meter000", [128., 0., 112., 32.], bend, Y);
        self.draw("g_meter000", [242., 0., 12., 32.], [bend + 112., Y, 66., 32.], WHITE);
        self.draw("g_meter000", [242., 32., 12., 32.], [w - bend, Y, bend, 32.], WHITE);
        self.piece("g_meter000", [128., 32., 112., 32.], w - bend - 112., Y);
        self.draw("g_meter000", [114., 32., 12., 32.], [w - bend - 178., Y, 66., 32.], WHITE);
        for (i, p) in f.players.iter().enumerate() {
            let life = f32::from(p.life);
            self.life(i, f32::from(p.shown) / life, [200, 30, 24, 255]);
            let now = f32::from(p.hp) / life;
            let tint = if now < 0.25 { [255, 96, 32, 255] } else { [250, 214, 40, 255] };
            self.life(i, now, tint);
        }
        self.piece("g_meter000", [0., 64., 160., 48.], half - 80., Y - 6.);
        // the clock in the oval
        if f.mode == Mode::Practice {
            self.glow("g_meter002", [64., 160., 64., 32.], [half - 32., Y + 4., 64., 32.], 1.);
        } else {
            self.clock(f, Y);
        }
        for (i, p) in f.players.iter().enumerate() {
            let right = i == 1;
            let x = |x: f32, wide: f32| if right { w - x - wide } else { x };
            self.name(p.fighter, if right { w - 10. } else { 10. }, Y + 21., 0.8, right);
            // a light for each round that is won
            for k in 0..2 {
                let at = [x(half - 130. - 40. * k as f32, 48.), Y + 27., 48., 32.];
                self.draw("g_meter000", [160., 96., 48., 32.], at, WHITE);
                if f.wins[i] > k {
                    self.glow("g_meter001", [0., 0., 48., 32.], at, 0.9);
                }
            }
            self.power(right, p.power, time);
            if p.combo > 1 {
                let digits = p.combo.to_string();
                let mut at = if right { w - 86. - 40. * digits.len() as f32 } else { 20. };
                for d in digits.bytes().map(|d| f32::from(d - b'0')) {
                    let from = [32. * (d % 8.), 32. * (d / 8.).floor(), 32., 32.];
                    self.glow("g_meter002", from, [at, 112., 40., 40.], 1.);
                    at += 36.;
                }
                self.glow("g_meter002", [0., 64., 48., 32.], [at + 4., 112., 60., 40.], 1.);
            }
        }
        if let Some((note, i, age)) = f.note {
            let from = match note {
                Note::First => [80., 64., 176., 32.],
                Note::Counter => [96., 32., 160., 32.],
            };
            let at = if i == 0 { 14. } else { w - 14. - from[2] };
            self.glow("g_meter002", from, [at, 156., from[2], 32.], f32::from(70 - age) / 20.);
        }
    }
    /// The gauge at the bottom, and the full stocks as a number in its oval.
    fn power(&mut self, right: bool, power: u16, time: u32) {
        const Y: f32 = 406.;
        let w = self.wide;
        let max = power >= POWER;
        let part = if max { 1. } else { f32::from(power % STOCK) / f32::from(STOCK) };
        let beat = 0.5 + 0.5 * (time as f32 * 0.2).sin();
        let tint = if max { [255, 150 + (beat * 90.) as u8, 40, 255] } else { [40, 150, 255, 255] };
        // the fill grows from the oval on
        let full = 188. * part;
        if right {
            self.draw("g_meter000", [194., 64., 30., 32.], [w - 266., Y, 30., 32.], WHITE);
            self.draw("g_meter000", [2., 0., 12., 32.], [w - 236., Y, 140., 32.], WHITE);
            self.draw("g_meter003", [208. - full, 32., full, 16.], [w - 64. - full, Y + 14., full, 16.], tint);
            self.piece("g_meter000", [16., 0., 96., 32.], w - 96., Y);
        } else {
            self.draw("g_meter000", [160., 64., 30., 32.], [236., Y, 30., 32.], WHITE);
            self.draw("g_meter000", [98., 32., 12., 32.], [96., Y, 140., 32.], WHITE);
            self.mirrored("g_meter003", [208. - full, 32., full, 16.], [64., Y + 14., full, 16.], tint);
            self.piece("g_meter000", [0., 32., 96., 32.], 0., Y);
        }
        let n = f32::from(power / STOCK);
        let row = if max { 192. } else { 128. };
        let x = if right { w - 52. } else { 20. };
        self.glow("g_meter002", [32. * n, row, 32., 32.], [x, Y, 32., 32.], 1.);
        if max {
            self.draw(
                "g_meter003",
                [48., 80., 80., 16.],
                [if right { w - 190. } else { 110. }, Y + 13., 80., 16.],
                WHITE,
            );
        }
    }
    fn battle(&mut self, g: &Session, scene: &Scene, size: [f32; 2]) {
        let Some(f) = &g.game else { return };
        let crowd = f.players.len() > 2;
        if crowd {
            self.tags(scene, &g.party, f, size);
            self.crowd(&g.party, f);
        } else {
            self.bars(f, f.ticks);
        }
        let (x, y) = (self.wide * 0.5, 170.);
        if f.paused {
            self.fill([0., 0., self.wide, HIGH], [0, 0, 0, 120]);
            self.text(x, y + 20., 40., Align::Center, WHITE, "PAUSE");
            self.text(
                x,
                y + 66.,
                17.,
                Align::Center,
                GOLD,
                if f.mode == Mode::Party {
                    "START  resume       \u{d7}  restart       SELECT  leave"
                } else {
                    "START  resume       \u{d7}  restart       SELECT  main menu"
                },
            );
            return;
        }
        match f.phase {
            Phase::Ready(n) if n > 30 => {
                let n = f.round.min(5);
                let digit = match n {
                    1 => [64., 128., 64., 64.],
                    2 => [64., 64., 64., 64.],
                    3 => [128., 64., 64., 64.],
                    4 => [192., 64., 64., 64.],
                    _ => [0., 128., 64., 64.],
                };
                let round = ("g_anno002", [48., 0., 208., 64.]);
                self.words(&[round, ("g_anno002", [0., 64., 64., 64.]), ("g_anno002", digit)], x, y, 1.);
            }
            Phase::Ready(_) => {
                // FIGHT!! is cut in three
                self.piece("g_anno003", [0., 0., 256., 80.], x - 192., y - 8.);
                self.piece("g_anno003", [0., 80., 128., 48.], x + 64., y - 8.);
                self.piece("g_anno003", [128., 80., 128., 32.], x + 64., y + 40.);
            }
            Phase::Result(n) if n < 50 => {
                if f.time == 0 {
                    self.words(&[("g_anno006", [48., 128., 208., 64.])], x, y - 36., 1.);
                    self.words(&[("g_anno006", [0., 192., 224., 64.])], x, y + 32., 1.);
                } else {
                    if f.players.iter().all(|p| p.hp == 0) {
                        self.words(&[("g_anno004", [0., 128., 224., 48.])], x, y - 54., 1.);
                    }
                    self.words(&[("g_anno004", [0., 176., 96., 80.])], x - 54., y, 1.);
                    self.words(&[("g_anno004", [96., 176., 80., 80.])], x + 54., y, 1.);
                    for x in [x + 4., x + 100.] {
                        self.words(&[("g_anno004", [224., 128., 32., 32.])], x, y + 48., 1.);
                    }
                }
            }
            Phase::Result(_) => match f.winner() {
                Some(i) => {
                    // partners win together
                    let ids: Vec<_> = (0..f.players.len()).filter(|&k| f.side(k) == i).collect();
                    let p = &f.players[ids[0]];
                    let size = if ids.len() > 1 { 1.1 } else { 1.4 };
                    let widths = ids.iter().map(|&k| plate(f.players[k].fighter).1[2] * size);
                    let mut at = x - widths.sum::<f32>() * 0.5;
                    for &k in &ids {
                        let id = f.players[k].fighter;
                        self.name(id, at, y - 56., size, false);
                        at += plate(id).1[2] * size;
                    }
                    self.words(&[("g_anno004", [0., 0., 256., 64.]), ("g_anno004", [0., 64., 48., 64.])], x, y, 1.);
                    if !crowd && p.hp == p.life {
                        let list = [[176., 64., 80., 64.], [0., 128., 256., 64.], [0., 192., 16., 64.]];
                        self.words(&list.map(|r| ("g_anno005", r)), x, y + 70., 0.8);
                    }
                }
                None => {
                    self.words(&[("g_anno006", [16., 0., 240., 64.])], x, y - 36., 1.);
                    self.words(&[("g_anno006", [0., 64., 240., 64.])], x, y + 32., 1.);
                }
            },
            Phase::Play => {}
        }
        let small = if f.finished() && matches!(f.phase, Phase::Result(45..)) {
            "PRESS START".into()
        } else if f.mode == Mode::Party && g.party.leaving > 0 {
            "SELECT AGAIN: LEAVE THE ROOM".into()
        } else if f.mode == Mode::Party && g.party.stalled > 30 {
            "WAITING FOR THE OTHERS".into()
        } else if f.mode == Mode::Demo {
            "DEMO   /   PRESS START".into()
        } else if f.mode == Mode::Arcade {
            format!("{} / {}", g.bout + 1, crate::LADDER)
        } else {
            return;
        };
        self.text(x, 432., 15., Align::Center, WHITE, small);
    }
}

/// Where on the screen a place is.
fn project(scene: &Scene, place: Vec3, [w, h]: [f32; 2]) -> Option<Vec2> {
    let eye = Vec3::from(scene.eye);
    let ahead = (Vec3::from(scene.target) - eye).normalize_or(Vec3::Z);
    let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    let spot = place - eye;
    let depth = spot.dot(ahead);
    let k = 0.5 * h / (depth * (scene.fov * 0.5).tan());
    let up = right.cross(ahead);
    (depth > 0.1).then(|| Vec2::new(w, h) * 0.5 + Vec2::new(spot.dot(right), -spot.dot(up)) * k)
}

/// What a player is called in a match of up to four.
fn seat(party: &Party, humans: usize, i: usize) -> String {
    if i >= humans {
        "CPU".into()
    } else if party.online() && party.seat == i {
        "YOU".into()
    } else {
        format!("{}P", i + 1)
    }
}

pub fn draw(data: &Catalog, g: &Session, scene: &Scene, [w, h]: [f32; 2]) -> Vec<Draw> {
    // a window that is higher than the disc's screen has bars of its own at the bottom
    let scale = (h / HIGH).min(w / 640.).max(0.01);
    let mut s = Screen { out: vec![], art: &data.art, scale, wide: w / scale };
    match g.page {
        Page::Menu => s.menu(g),
        Page::Select(side) => s.select(g, side),
        Page::Stage => s.stage(data, g),
        Page::Gallery => {
            let clips = &data.model(g.picks[0]).clips;
            let (name, frames) = &clips[g.clip];
            s.name(g.picks[0].id, 12., 10., 1.1, false);
            s.text(20., 58., 15., Align::Left, GOLD, format!("{name}   {}/{}   {frames}", g.clip + 1, clips.len()));
            let length = (*frames as u32).max(1);
            s.fill([0., 408., s.wide, 4.], [20, 22, 30, 200]);
            s.fill([0., 408., s.wide * (g.time % length) as f32 / length as f32, 4.], GOLD);
            let play = if g.paused { "play" } else { "pause" };
            let help = format!(
                "\u{25a1} \u{25b3}  motion       \u{d7}  {play}       \u{25cb}  stage       arrows  camera       START  back"
            );
            s.text(s.wide * 0.5, 430., 14., Align::Center, WHITE, help);
        }
        Page::Battle => s.battle(g, scene, [w, h]),
        Page::Party => s.party(g, data),
        Page::Clear => {
            let (x, id) = (s.wide * 0.5, g.picks[0].id);
            s.wall(g.time);
            s.name(id, x - plate(id).1[2] * 0.8, 130., 1.6, false);
            s.words(&[("g_anno004", [0., 0., 256., 64.]), ("g_anno004", [0., 64., 48., 64.])], x, 200., 1.);
            s.text(x, 320., 18., Align::Center, WHITE, "PRESS START");
        }
    }
    s.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fighter_has_a_name() {
        let all: std::collections::HashSet<_> =
            (0..FACES.len()).map(plate).map(|(s, r)| (s, r.map(|x| x as u32))).collect();
        assert_eq!(all.len(), FACES.len());
        assert!(!all.contains(&('a', [160, 224, 96, 32])), "one is the question mark");
    }
}
