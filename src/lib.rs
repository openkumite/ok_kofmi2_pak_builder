//! The CLI and OpenKumite's installable module share one disc-to-pak pipeline.
use anyhow::{Context, Result, ensure};
use ok_converter_common::disc::Disc;
use ok_kofmi2_converter::pack;
use ok_pak_common::builder::{Game, Input, InputKind, Job, Out, Pak, PakBuilder, Part, Renamed, Sources, Vfs};

const LOGIC: &[u8] = include_bytes!("../logic/kofmi2.wasm");
const MUSIC_BYTES: u64 = 282_000_000;

pub const GAME: Game = Game {
    id: pack::KIND,
    name: "The King of Fighters: Maximum Impact 2",
    version: env!("CARGO_PKG_VERSION"),
    data: 2,
    stage: Some("ALPHA"),
    inputs: &[Input {
        id: pack::KIND,
        name: "The King of Fighters: Maximum Impact 2",
        about: "PlayStation 2, Europe and Australia (SLES-54255). Local fights with the disc's own moves, and a motion gallery.",
        choose: "Choose the European disc image (.iso, .chd, .cue with .bin), or a .zip or .7z containing it.",
        required: true,
        kind: InputKind::Image,
        types: &[],
        bytes: 875_000_000,
        optional: &[Part { id: pack::OPTIONAL[0].0, name: "Music", bytes: MUSIC_BYTES }],
    }],
};

pub struct Kofmi2;

// Pak::take adds assets/ itself. Keep the converter's manifest separate from
// the engine manifest that Pak::new writes at the root.
fn destination(path: &str) -> Option<String> {
    match path {
        "manifest.json" => Some(path.to_owned()),
        _ => path.strip_prefix("assets/").map(str::to_owned),
    }
}

/// The disc's files as the game's logic reads them, without the parts to `skip` (`pack::OPTIONAL`).
pub fn convert(disc: &Disc, job: &Job, to: &dyn Vfs, skip: &[&str]) -> Result<()> {
    pack::convert(&job.ctx(&Renamed { to, name: &destination }), disc.data()?, skip)
}

impl PakBuilder for Kofmi2 {
    fn games(&self) -> &'static [Game] {
        &[GAME]
    }

    fn logic(&self) -> &'static [u8] {
        LOGIC
    }

    fn build(&self, game: &str, from: &Sources, job: &Job, out: &mut dyn Out) -> Result<()> {
        ensure!(game == GAME.id, "no game {game}");
        job.go()?;
        let source = from.get(game).context("the kofmi2 disc is missing")?;
        let skip: Vec<_> = source.skip.iter().map(String::as_str).collect();
        let disc = job.disc(from, game)?;
        let files = job.folder(game);
        (job.log)("[kofmi2] Converting the European disc");
        convert(&disc, job, &files, &skip)?;
        (job.log)("[kofmi2] Writing the OpenKumite pak");
        let pak = Pak::new(&GAME, LOGIC, job, out)?;
        pak.take(&files)?;
        pak.finish()
    }
}
