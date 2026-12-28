//! Exercises, routine, sessions and progression rules: pure logic shared by server
//! and browser.
//!
//! Weights are in grams, so that half-kilo plates stay exact. The load of a set means:
//! grams on each side for a barbell, the weight of each dumbbell, the extra weight
//! for a bodyweight exercise.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const KG: u32 = 1000;
/// Sessions in a row needed before proposing a change.
pub const STREAK: usize = 2;
/// After this many days without training, a lighter session is offered.
pub const LONG_BREAK_DAYS: i64 = 14;
/// Sessions with an exercise during which an easy rating makes a bigger jump, to
/// find the right weight soon.
pub const CALIBRATION: usize = 3;
/// Plate sizes that can be added, biggest first.
pub const PLATE_SIZES: [u32; 11] = [25 * KG, 20 * KG, 15 * KG, 10 * KG, 5 * KG, 2_500, 2 * KG, 1_250, KG, 500, 250];
/// Pairs of plates the app may propose to buy, biggest first.
const BUY_SIZES: [u32; 8] = [20 * KG, 15 * KG, 10 * KG, 5 * KG, 2 * KG, KG, 500, 250];
/// Pause after a warm-up set.
pub const RAMP_REST: u32 = 60;
/// Seconds to do a set, for the estimated length of a session.
const SET_TIME: u32 = 45;
const WARMUP_TIME: u32 = 300;
/// Pause of a strength exercise (5 repetitions) done alone.
const LONE_STRENGTH_REST: u32 = 120;

// ---------------------------------------------------------------------------
// Exercises

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Equipment {
    /// A barbell of the house, chosen by [`find_bar`].
    Bar(Grip),
    Dumbbells,
    /// One dumbbell, held with both hands.
    Dumbbell,
    Body,
}

/// Which barbell an exercise takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// Heavy: the straight bar with the most room (then the heaviest).
    Heavy,
    /// Light: the lightest bar, straight or curl.
    Light,
    /// The lightest curl bar, else the lightest straight one.
    Curl,
}

#[derive(Debug, PartialEq)]
pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    pub equipment: Equipment,
    /// Repetitions: from the first to the second, then more weight. Equal: strength
    /// work, only the weight grows.
    pub reps: (u32, u32),
    /// Repetitions counted for each leg.
    pub per_leg: bool,
    /// Load when it enters the routine.
    pub start: u32,
    /// Warm-up sets before the first one: repetitions and % of the weight.
    pub ramp: &'static [(u32, u32)],
    /// Mastered at the most repetitions, this exercise takes its place.
    pub then: Option<&'static str>,
    /// Bodyweight exercise that can get extra weight.
    pub weighted: bool,
    pub how: &'static str,
}

const BAR: Equipment = Equipment::Bar(Grip::Heavy);

pub const CATALOG: &[Info] = &[
    Info { id: "squat", name: "Squat", equipment: BAR, reps: (5, 5), per_leg: false, start: 25 * KG,
        ramp: &[(5, 50), (3, 75)], then: None, weighted: false, how: "Nel rack, con i fermi poco sotto la profondità del tuo squat." },
    Info { id: "bench", name: "Bench", equipment: BAR, reps: (5, 5), per_leg: false, start: 20 * KG,
        ramp: &[(5, 60)], then: None, weighted: false, how: "Nel rack, con i fermi all'altezza del petto: da solo è la sicurezza." },
    Info { id: "row", name: "Rematore", equipment: BAR, reps: (8, 12), per_leg: false, start: 15 * KG,
        ramp: &[], then: None, weighted: false, how: "Busto inclinato e schiena piatta, il bilanciere sale verso l'ombelico." },
    Info { id: "bicep", name: "Bicep", equipment: Equipment::Bar(Grip::Curl), reps: (10, 12), per_leg: false, start: 10 * KG,
        ramp: &[], then: None, weighted: false, how: "Gomiti fermi ai fianchi, senza slancio." },
    Info { id: "deadlift", name: "Deadlift", equipment: BAR, reps: (5, 5), per_leg: false, start: 25 * KG,
        ramp: &[(5, 50), (3, 75)], then: None, weighted: false, how: "Ogni ripetizione parte da ferma, a terra." },
    Info { id: "military", name: "Military", equipment: Equipment::Bar(Grip::Light), reps: (8, 10), per_leg: false, start: 11 * KG,
        ramp: &[(5, 60)], then: None, weighted: false, how: "In piedi, glutei e addome contratti, senza inarcare la schiena." },
    Info { id: "pullup", name: "Trazioni", equipment: Equipment::Body, reps: (3, 8), per_leg: false, start: 0,
        ramp: &[], then: None, weighted: true, how: "Dalla sbarra a braccia tese fino al mento sopra la sbarra." },
    Info { id: "negative", name: "Trazioni negative", equipment: Equipment::Body, reps: (3, 5), per_leg: false, start: 0,
        ramp: &[], then: Some("pullup"), weighted: false,
        how: "Sali con un salto o dalla panca, mento sopra la sbarra, poi scendi lentissimo: 3-5 secondi fino a braccia tese." },
    Info { id: "inv_row", name: "Rematore inverso", equipment: Equipment::Body, reps: (8, 12), per_leg: false, start: 0,
        ramp: &[], then: None, weighted: false,
        how: "Bilanciere nel rack all'altezza della vita, appeso sotto col corpo dritto: tira il petto alla sbarra. Più sei orizzontale, più è difficile." },
    Info { id: "lunge", name: "Affondi", equipment: Equipment::Dumbbells, reps: (10, 12), per_leg: true, start: 10 * KG,
        ramp: &[], then: None, weighted: false, how: "Un manubrio per mano, passo lungo, ginocchio dietro quasi a terra." },
    Info { id: "rdl", name: "Stacco rumeno", equipment: BAR, reps: (8, 12), per_leg: false, start: 20 * KG,
        ramp: &[], then: None, weighted: false, how: "Gambe quasi tese, il bilanciere scende lungo le cosce fino a metà tibia." },
    Info { id: "split", name: "Split squat bulgaro", equipment: Equipment::Dumbbells, reps: (8, 12), per_leg: true, start: 8 * KG,
        ramp: &[], then: None, weighted: false, how: "Piede dietro sulla panca, scendi sulla gamba davanti." },
    Info { id: "db_curl", name: "Curl manubri", equipment: Equipment::Dumbbells, reps: (10, 12), per_leg: false, start: 10 * KG,
        ramp: &[], then: None, weighted: false, how: "Alternati, palmo che ruota verso l'alto salendo." },
    Info { id: "hammer", name: "Hammer curl", equipment: Equipment::Dumbbells, reps: (10, 12), per_leg: false, start: 10 * KG,
        ramp: &[], then: None, weighted: false, how: "Palmi rivolti uno verso l'altro per tutta la salita." },
    Info { id: "incline", name: "Panca inclinata manubri", equipment: Equipment::Dumbbells, reps: (8, 12), per_leg: false, start: 12 * KG,
        ramp: &[], then: None, weighted: false, how: "Panca a 30°, i manubri scendono ai lati del petto." },
    Info { id: "goblet", name: "Goblet squat", equipment: Equipment::Dumbbell, reps: (8, 12), per_leg: false, start: 6 * KG,
        ramp: &[], then: None, weighted: false,
        how: "Un manubrio tenuto al petto con due mani, scendi con la schiena dritta e i talloni a terra." },
    Info { id: "pushup", name: "Piegamenti", equipment: Equipment::Body, reps: (6, 15), per_leg: false, start: 0,
        ramp: &[], then: None, weighted: false,
        how: "Corpo dritto dalla testa ai talloni. Se sono troppo difficili, mani appoggiate sulla panca." },
    Info { id: "db_bench", name: "Distensioni manubri", equipment: Equipment::Dumbbells, reps: (8, 12), per_leg: false, start: 4 * KG,
        ramp: &[], then: None, weighted: false,
        how: "Sdraiato sulla panca, i manubri salgono sopra il petto e scendono lenti ai lati." },
    Info { id: "db_rdl", name: "Stacco rumeno manubri", equipment: Equipment::Dumbbells, reps: (8, 12), per_leg: false, start: 6 * KG,
        ramp: &[], then: None, weighted: false,
        how: "Schiena dritta, ginocchia appena piegate: spingi indietro i fianchi e i manubri scendono lungo le gambe." },
];

/// Routines to start from, for a new person: id, name, for whom.
pub const TEMPLATES: [(&str, &str, &str); 3] = [
    ("adulto", "Adulto", "Sedute A/B con bilanciere, pesi di partenza come i tuoi: per chi si allena già."),
    ("principiante", "Principiante", "Le stesse sedute A/B, partendo quasi dal bilanciere vuoto per imparare la tecnica."),
    ("ragazzi", "Ragazzi", "Manubri e corpo libero, 8-12 ripetizioni, niente carichi pesanti: per chi ha 12-15 anni."),
];

const UNKNOWN: Info = Info {
    id: "", name: "Esercizio", equipment: Equipment::Body, reps: (8, 12), per_leg: false, start: 0, ramp: &[], then: None, weighted: false, how: "",
};

pub fn info(id: &str) -> &'static Info {
    CATALOG.iter().find(|i| i.id == id).unwrap_or(&UNKNOWN)
}

impl Info {
    /// What is lifted in all, in grams (0 for the body alone).
    pub fn total(&self, bars: &[Bar], load: u32) -> u32 {
        match self.equipment {
            Equipment::Bar(id) => find_bar(bars, id).weight + 2 * load,
            Equipment::Dumbbells => 2 * load,
            Equipment::Dumbbell | Equipment::Body => load,
        }
    }

    /// "58 kg", "manubri da 12 kg", "corpo libero", "+4 kg"
    pub fn weight(&self, bars: &[Bar], load: u32) -> String {
        match self.equipment {
            Equipment::Bar(_) => format!("{} kg", kg(self.total(bars, load))),
            Equipment::Dumbbells => format!("manubri da {} kg", kg(load)),
            Equipment::Dumbbell => format!("manubrio da {} kg", kg(load)),
            Equipment::Body if load == 0 => "corpo libero".into(),
            Equipment::Body => format!("+{} kg", kg(load)),
        }
    }

    /// "5", "10 per gamba"
    pub fn reps_text(&self, reps: u32) -> String {
        if self.per_leg { format!("{reps} per gamba") } else { reps.to_string() }
    }

    /// "Squat 5×58 kg"
    pub fn describe(&self, bars: &[Bar], reps: u32, load: u32) -> String {
        let space = if matches!(self.equipment, Equipment::Bar(_)) { "" } else { " " };
        format!("{} {}×{space}{}", self.name, self.reps_text(reps), self.weight(bars, load))
    }

    fn is_strength(&self) -> bool {
        self.reps.0 == self.reps.1
    }
}

// ---------------------------------------------------------------------------
// Routine

/// An exercise of a workout: `sets` sets of `reps` with `load`, after its warm-up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub exercise: String,
    pub sets: u32,
    pub reps: u32,
    pub load: u32,
    /// Seconds of pause after each set.
    pub rest: u32,
    /// Exercises taking turns in this place (this one among them).
    pub variants: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workout {
    pub name: String,
    /// The exercises of a block are done in turns (superset), one block after the other.
    pub blocks: Vec<Vec<Slot>>,
}

/// `count` plates of `size` grams, `thick` mm each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plates {
    pub size: u32,
    pub count: u32,
    /// 0: not given (saved by an older version), see [`Plates::thickness`].
    #[serde(default)]
    pub thick: u32,
}

impl Plates {
    pub fn new(size: u32, count: u32) -> Plates {
        Plates { size, count, thick: typical_thickness(size) }
    }

    /// Millimetres taken on the bar.
    pub fn thickness(&self) -> u32 {
        if self.thick > 0 { self.thick } else { typical_thickness(self.size) }
    }
}

/// Of a cast iron plate with a small hole, in mm: a start, to be measured.
pub fn typical_thickness(size: u32) -> u32 {
    match size {
        25_000.. => 52,
        20_000.. => 45,
        15_000.. => 38,
        10_000.. => 32,
        5_000.. => 24,
        2_500.. => 18,
        2_000.. => 16,
        1_250.. => 13,
        1_000.. => 12,
        500.. => 9,
        _ => 7,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarKind {
    #[default]
    Straight,
    /// Bent, for curls.
    Curl,
}

impl BarKind {
    pub fn label(self) -> &'static str {
        match self {
            BarKind::Straight => "dritto",
            BarKind::Curl => "curl",
        }
    }
}

/// A barbell of the house.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    /// Saved before the kind was there: straight.
    #[serde(default)]
    pub kind: BarKind,
    /// Grams.
    pub weight: u32,
    /// Millimetres free for the plates on each side.
    pub sleeve: u32,
}

impl Bar {
    pub fn new(kind: BarKind, weight: u32) -> Bar {
        Bar { kind, weight, sleeve: 130 }
    }

    /// "Bilanciere dritto da 8 kg"
    pub fn name(&self) -> String {
        format!("Bilanciere {} da {} kg", self.kind.label(), kg(self.weight))
    }
}

pub fn default_bars() -> Vec<Bar> {
    // sleeves: 10 + 5 + 5 + 2 + 2 + 1 kg fit on the 8 kg one, and nothing more
    vec![Bar::new(BarKind::Straight, 8 * KG), Bar::new(BarKind::Curl, 6 * KG)]
}

/// The barbell for `grip` among `bars`, if one fits.
pub fn bar_index(bars: &[Bar], grip: Grip) -> Option<usize> {
    let all = bars.iter().enumerate();
    let straight = || all.clone().filter(|(_, b)| b.kind == BarKind::Straight);
    let lightest = |it: &mut dyn Iterator<Item = (usize, &Bar)>| it.min_by_key(|(i, b)| (b.weight, *i)).map(|(i, _)| i);
    match grip {
        Grip::Heavy => straight().max_by_key(|(i, b)| (b.sleeve, b.weight, std::cmp::Reverse(*i))).map(|(i, _)| i),
        Grip::Light => lightest(&mut all.clone()),
        Grip::Curl => lightest(&mut all.clone().filter(|(_, b)| b.kind == BarKind::Curl))
            .or_else(|| lightest(&mut straight())),
    }
}

/// The barbell for `grip`; with none fitting, one weighing nothing (shown as missing).
pub fn find_bar(bars: &[Bar], grip: Grip) -> Bar {
    bar_index(bars, grip).map_or(Bar { kind: BarKind::Straight, weight: 0, sleeve: u32::MAX }, |i| bars[i].clone())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub warmup: Vec<String>,
    /// Done in turns, one per session.
    pub workouts: Vec<Workout>,
    pub plates: Vec<Plates>,
    /// Shared by everybody, like the plates.
    #[serde(default = "default_bars")]
    pub bars: Vec<Bar>,
    /// Sessions of a workout before proposing the next variant of an exercise.
    pub rotate_after: u32,
}

/// One set of a session: what was planned and what was done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetRecord {
    pub exercise: String,
    /// A warm-up set: not counted by the progression.
    pub ramp: bool,
    pub target_reps: u32,
    pub target_load: u32,
    pub load: u32,
    /// `None`: not done (skipped, or the session ended before).
    pub reps: Option<u32>,
    /// Seconds of pause after it.
    pub rest: u32,
    /// When it was recorded (Unix time, seconds); `None` if not done, or before this was kept.
    #[serde(default)]
    pub at: Option<i64>,
}

/// How an exercise felt, from the repetitions left in reserve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rating {
    /// 3 or more left.
    Easy,
    /// 1-2 left.
    Right,
    /// None left.
    Hard,
}

impl Rating {
    pub const ALL: [Rating; 3] = [Rating::Easy, Rating::Right, Rating::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Rating::Easy => "Facile",
            Rating::Right => "Giusto",
            Rating::Hard => "Al limite",
        }
    }

    /// Repetitions that were left.
    pub fn reserve(self) -> &'static str {
        match self {
            Rating::Easy => "3 o più in più",
            Rating::Right => "1–2 in più",
            Rating::Hard => "nessuna in più",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feel {
    pub exercise: String,
    pub rating: Rating,
}

/// Rates `exercise`, in place of the rating it had.
pub fn rate(feel: &mut Vec<Feel>, exercise: &str, rating: Rating) {
    match feel.iter_mut().find(|f| f.exercise == exercise) {
        Some(f) => f.rating = rating,
        None => feel.push(Feel { exercise: exercise.into(), rating }),
    }
}

/// The exercises that can be rated, in order: at least one set done, warm-up aside.
pub fn ratable(sets: &[SetRecord]) -> Vec<&str> {
    let mut seen: Vec<&str> = Vec::new();
    for s in sets.iter().filter(|s| !s.ramp && s.reps.is_some()) {
        if !seen.contains(&s.exercise.as_str()) {
            seen.push(&s.exercise);
        }
    }
    seen
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    /// Made on the phone, so that sending it twice saves it once.
    pub id: String,
    /// Who did it.
    #[serde(default)]
    pub profile: i64,
    pub workout: String,
    /// Unix time, seconds.
    pub started_at: i64,
    pub ended_at: i64,
    /// Lighter than the routine after a long break: ignored by the progression.
    pub light: bool,
    pub sets: Vec<SetRecord>,
    /// How the exercises felt, for those rated.
    #[serde(default)]
    pub feel: Vec<Feel>,
}

/// A person training, with their own routine and sessions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: i64,
    pub name: String,
}

/// What one person sees: everybody's names, their routine and sessions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub profiles: Vec<Profile>,
    /// The person, 0 if none chosen yet (or no longer there).
    pub profile: i64,
    pub plan: Plan,
    /// Newest first.
    pub sessions: Vec<Session>,
}

impl Slot {
    fn new(exercise: &str, sets: u32, reps: u32, load: u32, rest: u32, variants: &[&str]) -> Slot {
        Slot {
            exercise: exercise.into(),
            sets,
            reps,
            load: load * KG,
            rest,
            variants: variants.iter().map(|v| v.to_string()).collect(),
        }
    }

    pub fn info(&self) -> &'static Info {
        info(&self.exercise)
    }
}

impl Plan {
    /// The routine the app starts from: two full-body workouts taking turns.
    pub fn initial() -> Plan {
        let a = Workout {
            name: "A".into(),
            blocks: vec![
                vec![Slot::new("squat", 3, 5, 25, 150, &[])],
                // the bench alone, then row and curl in turns: two different bars, plates
                // changed only to unload (squat 25, bench 20, row 15)
                vec![Slot::new("bench", 3, 5, 20, LONE_STRENGTH_REST, &[])],
                vec![Slot::new("row", 3, 8, 15, 90, &[]), Slot::new("bicep", 3, 10, 10, 75, &["bicep", "db_curl", "hammer"])],
            ],
        };
        let b = Workout {
            name: "B".into(),
            blocks: vec![
                vec![Slot::new("deadlift", 2, 5, 25, 180, &[])],
                vec![Slot::new("military", 3, 8, 11, 90, &[]), Slot::new("negative", 3, 3, 0, 90, &[])],
                vec![Slot::new("lunge", 3, 10, 10, 75, &["lunge", "rdl", "split"]), Slot::new("inv_row", 2, 8, 0, 75, &[])],
            ],
        };
        Plan {
            warmup: vec!["100 Jumping jack".into(), "15 Squat senza pesi".into()],
            workouts: vec![a, b],
            plates: [(10, 2), (5, 6), (2, 10), (1, 10)].map(|(size, count)| Plates::new(size * KG, count)).to_vec(),
            bars: default_bars(),
            rotate_after: 6,
        }
    }

    /// The routine called `template` (see [`TEMPLATES`]).
    pub fn template(template: &str) -> Plan {
        match template {
            "principiante" => Plan::beginner(),
            "ragazzi" => Plan::youth(),
            _ => Plan::initial(),
        }
    }

    /// The same workouts, almost with the empty bar.
    fn beginner() -> Plan {
        let mut plan = Plan::initial();
        for slot in plan.workouts.iter_mut().flat_map(|w| w.blocks.iter_mut().flatten()) {
            slot.load = KG * match slot.exercise.as_str() {
                "squat" | "bench" | "row" => 5,
                "deadlift" => 10,
                "bicep" | "military" => 2,
                "lunge" => 4,
                _ => 0,
            };
        }
        plan
    }

    /// For a young beginner: technique, dumbbells and bodyweight, 8-12 repetitions.
    fn youth() -> Plan {
        let a = Workout {
            name: "A".into(),
            blocks: vec![
                vec![Slot::new("goblet", 3, 10, 6, 90, &[])],
                vec![Slot::new("pushup", 3, 6, 0, 60, &[]), Slot::new("inv_row", 3, 8, 0, 60, &[])],
                vec![Slot::new("lunge", 2, 8, 2, 60, &[])],
            ],
        };
        let b = Workout {
            name: "B".into(),
            blocks: vec![
                vec![Slot::new("db_rdl", 3, 10, 6, 90, &[])],
                vec![Slot::new("db_bench", 3, 10, 4, 60, &[]), Slot::new("negative", 2, 3, 0, 60, &[])],
                vec![Slot::new("split", 2, 8, 2, 60, &[])],
            ],
        };
        Plan { workouts: vec![a, b], ..Plan::initial() }
    }

    /// Fixes a routine saved before: two exercises in turns on the same bar meant changing
    /// its plates at every set. The second one goes in turns with the next exercise done
    /// alone on something else, or alone after the first.
    pub fn untangle(&mut self) {
        let bars = self.bars.clone();
        let same_bar = |a: &Slot, b: &Slot| same_bar(&bars, a, b);
        for workout in &mut self.workouts {
            while let Some(i) = workout.blocks.iter().position(|b| b.len() == 2 && same_bar(&b[0], &b[1])) {
                let second = workout.blocks[i].pop().expect("two slots");
                let first = &mut workout.blocks[i][0];
                let info = first.info();
                if info.reps.0 == info.reps.1 {
                    first.rest = first.rest.max(LONE_STRENGTH_REST);
                }
                let partner = (i + 1..workout.blocks.len())
                    .find(|&j| workout.blocks[j].len() == 1 && !same_bar(&workout.blocks[j][0], &second));
                match partner {
                    Some(j) => workout.blocks[j].insert(0, second),
                    None => workout.blocks.insert(i + 1, vec![second]),
                }
            }
        }
    }

    /// The sets of a new session of `workout`, none done yet: the warm-up of each
    /// exercise of a block, then its sets in turns.
    pub fn records(&self, workout: usize) -> Vec<SetRecord> {
        let mut out = Vec::new();
        for block in &self.workouts[workout].blocks {
            for slot in block {
                let info = slot.info();
                for &(reps, percent) in info.ramp {
                    let load = ramp_load(&self.plates, &self.bars, info, slot.load, percent);
                    out.push(record(slot, reps, load, true, RAMP_REST));
                }
            }
            let most = block.iter().map(|s| s.sets).max().unwrap_or(0);
            for i in 0..most {
                for slot in block.iter().filter(|s| i < s.sets) {
                    out.push(record(slot, slot.reps, slot.load, false, slot.rest));
                }
            }
        }
        if let Some(last) = out.last_mut() {
            last.rest = 0;
        }
        out
    }

    /// The workout of the next session: the one after the last done.
    pub fn next_workout(&self, sessions: &[Session]) -> usize {
        let last = sessions.first().and_then(|s| self.workouts.iter().position(|w| w.name == s.workout));
        last.map_or(0, |i| (i + 1) % self.workouts.len())
    }

    /// The routine for the first session after a long break.
    pub fn light(&self) -> Plan {
        let mut plan = self.clone();
        let (plates, bars) = (plan.plates.clone(), plan.bars.clone());
        for slot in plan.workouts.iter_mut().flat_map(|w| w.blocks.iter_mut().flatten()) {
            lighten(slot, &plates, &bars);
        }
        plan
    }
}

/// The barbell of `slot` among `bars`.
fn bar_of(bars: &[Bar], slot: &Slot) -> Option<usize> {
    let Equipment::Bar(grip) = slot.info().equipment else { return None };
    bar_index(bars, grip)
}

/// Both on the same barbell.
fn same_bar(bars: &[Bar], a: &Slot, b: &Slot) -> bool {
    bar_of(bars, a).is_some_and(|x| bar_of(bars, b) == Some(x))
}

fn record(slot: &Slot, reps: u32, load: u32, ramp: bool, rest: u32) -> SetRecord {
    SetRecord {
        exercise: slot.exercise.clone(),
        ramp,
        target_reps: reps,
        target_load: load,
        load,
        reps: None,
        rest,
        at: None,
    }
}

/// Load of a warm-up set: `percent` of the weight of the sets, rounded down.
fn ramp_load(plates: &[Plates], bars: &[Bar], info: &Info, load: u32, percent: u32) -> u32 {
    let Equipment::Bar(id) = info.equipment else { return load * percent / 100 };
    let bar = find_bar(bars, id);
    let total = info.total(bars, load) * percent / 100;
    let side = total.saturating_sub(bar.weight) / 2;
    *loadable(plates, bar.sleeve).range(..=side).next_back().unwrap_or(&0)
}

/// Estimated seconds of a set and its pause.
fn set_seconds(s: &SetRecord) -> u32 {
    (if info(&s.exercise).per_leg { 2 * SET_TIME } else { SET_TIME }) + s.rest
}

/// Estimated minutes of a session.
pub fn minutes(sets: &[SetRecord]) -> u32 {
    (WARMUP_TIME + sets.iter().map(set_seconds).sum::<u32>()).div_ceil(60)
}

/// Estimated seconds still to go: the warm-up if not done, then the sets from `position`
/// (the pause after the last one is 0).
pub fn seconds_left(sets: &[SetRecord], position: usize, warmed_up: bool) -> u32 {
    let warmup = if warmed_up { 0 } else { WARMUP_TIME };
    warmup + sets.get(position..).unwrap_or_default().iter().map(set_seconds).sum::<u32>()
}

impl Session {
    /// Kilos moved: weight by repetitions, in grams.
    pub fn volume(&self, bars: &[Bar]) -> u64 {
        let set = |s: &SetRecord| {
            let info = info(&s.exercise);
            let reps = s.reps.unwrap_or(0) * if info.per_leg { 2 } else { 1 };
            u64::from(info.total(bars, s.load)) * u64::from(reps)
        };
        self.sets.iter().map(set).sum()
    }

    /// Minutes spent on `exercise`: before each of its sets, the time since the set
    /// recorded before it (or since the start). `None` without the times of the sets.
    pub fn minutes_on(&self, exercise: &str) -> Option<i64> {
        let mut before = self.started_at;
        let mut total = None;
        for s in &self.sets {
            let Some(at) = s.at else { continue };
            if s.exercise == exercise {
                *total.get_or_insert(0) += at - before;
            }
            before = at;
        }
        total.map(|t: i64| (t + 30) / 60)
    }

    /// The exercises done, in order.
    pub fn exercises(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        for s in &self.sets {
            if !seen.contains(&s.exercise.as_str()) {
                seen.push(&s.exercise);
            }
        }
        seen
    }

    /// What shows the progress of an exercise: the heaviest weight lifted (kilos),
    /// or for the body alone the repetitions of the sets.
    pub fn best(&self, bars: &[Bar], exercise: &str) -> Option<f64> {
        let info = info(exercise);
        let done = || self.sets.iter().filter(|s| s.exercise == exercise && s.reps > Some(0));
        done().next()?;
        Some(match info.equipment {
            Equipment::Body => done().filter(|s| !s.ramp).map(|s| f64::from(s.reps.unwrap_or(0))).sum(),
            Equipment::Bar(_) => f64::from(done().map(|s| info.total(bars, s.load)).max()?) / f64::from(KG),
            Equipment::Dumbbells | Equipment::Dumbbell => f64::from(done().map(|s| s.load).max()?) / f64::from(KG),
        })
    }

    fn work<'a>(&'a self, exercise: &'a str) -> impl Iterator<Item = &'a SetRecord> {
        self.sets.iter().filter(move |s| s.exercise == exercise && !s.ramp)
    }

    pub fn rating(&self, exercise: &str) -> Option<Rating> {
        self.feel.iter().find(|f| f.exercise == exercise).map(|f| f.rating)
    }

    fn outcome(&self, exercise: &str) -> Outcome {
        if self.work(exercise).any(|s| s.reps.is_some_and(|r| r < s.target_reps || s.load < s.target_load)) {
            Outcome::Failed
        } else if self.work(exercise).all(|s| s.reps.is_some()) {
            match self.rating(exercise) {
                Some(Rating::Easy) => Outcome::Easy,
                Some(Rating::Hard) => Outcome::Hard,
                _ => Outcome::Done,
            }
        } else {
            Outcome::Partial
        }
    }

    /// Whether this session followed what the plan asks now for the exercise.
    fn follows(&self, plan: &Plan, workout: usize, exercise: &str) -> bool {
        let planned = plan.records(workout);
        let planned = planned.iter().filter(|s| s.exercise == exercise && !s.ramp);
        self.workout == plan.workouts[workout].name
            && self
                .work(exercise)
                .map(|s| (s.target_reps, s.target_load))
                .eq(planned.map(|s| (s.target_reps, s.target_load)))
    }
}

// ---------------------------------------------------------------------------
// Plates

/// For every weight per side that the plates allow on a sleeve of `sleeve` mm, the
/// thinnest way to make it: (mm, plates biggest first).
fn ways(plates: &[Plates], sleeve: u32) -> BTreeMap<u32, (u32, Vec<u32>)> {
    let mut pairs: Vec<(u32, u32)> = plates
        .iter()
        .flat_map(|p| std::iter::repeat_n((p.size, p.thickness()), (p.count / 2) as usize))
        .collect();
    pairs.sort_unstable_by(|a, b| b.cmp(a));
    let mut all = BTreeMap::from([(0, (0, Vec::new()))]);
    for (size, thick) in pairs {
        let before: Vec<_> = all.iter().map(|(&w, (t, on))| (w + size, t + thick, on.clone())).collect();
        for (w, t, mut on) in before {
            if t <= sleeve && all.get(&w).is_none_or(|(best, _)| t < *best) {
                on.push(size);
                all.insert(w, (t, on));
            }
        }
    }
    all
}

/// Every weight that fits on each side of a bar with `sleeve` mm, with the plates available.
pub fn loadable(plates: &[Plates], sleeve: u32) -> BTreeSet<u32> {
    ways(plates, sleeve).into_keys().collect()
}

/// Plates for one side adding up to `side`, biggest first, taking the least room;
/// `None` if impossible.
pub fn load(plates: &[Plates], sleeve: u32, side: u32) -> Option<Vec<u32>> {
    ways(plates, sleeve).remove(&side).map(|(_, on)| on)
}

/// The most that fits on each side of `bar`, and how.
pub fn most(plates: &[Plates], bar: &Bar) -> (u32, Vec<u32>) {
    let ways = ways(plates, bar.sleeve);
    let (&side, (_, on)) = ways.last_key_value().expect("0 is always there");
    (side, on.clone())
}

/// The next load up (or down): what plates and bar allow on a barbell, a kilo otherwise.
pub fn step_load(plates: &[Plates], bars: &[Bar], exercise: &str, load: u32, up: bool) -> u32 {
    match info(exercise).equipment {
        Equipment::Bar(id) => {
            let all = loadable(plates, find_bar(bars, id).sleeve);
            let next = if up { all.range(load + 1..).next() } else { all.range(..load).next_back() };
            *next.unwrap_or(&load)
        }
        Equipment::Dumbbells | Equipment::Dumbbell if up => load + KG,
        Equipment::Dumbbells | Equipment::Dumbbell => load.saturating_sub(KG).max(KG),
        Equipment::Body if up => load + KG,
        Equipment::Body => load.saturating_sub(KG),
    }
}

/// The biggest single pair of plates that, bought, makes `side` loadable: big plates
/// also leave room on the bar.
fn pair_to_buy(plates: &[Plates], sleeve: u32, side: u32) -> Option<u32> {
    BUY_SIZES.into_iter().find(|&size| load(&with_pair(plates, size), sleeve, side).is_some())
}

fn with_pair(plates: &[Plates], size: u32) -> Vec<Plates> {
    let mut plates = plates.to_vec();
    match plates.iter_mut().find(|p| p.size == size) {
        Some(p) => p.count += 2,
        None => plates.push(Plates::new(size, 2)),
    }
    plates
}

/// The plates left for `slot` while the other exercise of its block, on the other
/// barbell, keeps its own on.
fn free_plates(plan: &Plan, workout: usize, slot: &Slot) -> Vec<Plates> {
    let mut plates = plan.plates.clone();
    let Some(mine) = bar_of(&plan.bars, slot) else { return plates };
    let block = plan.workouts[workout].blocks.iter().find(|b| b.iter().any(|s| s.exercise == slot.exercise));
    let partner = block.into_iter().flatten().find_map(|s| {
        bar_of(&plan.bars, s).filter(|&other| other != mine).map(|other| (s, other))
    });
    let Some((partner, other)) = partner else { return plates };
    for size in load(&plates, plan.bars[other].sleeve, partner.load).unwrap_or_default() {
        if let Some(p) = plates.iter_mut().find(|p| p.size == size) {
            p.count = p.count.saturating_sub(2);
        }
    }
    plates
}

/// "26", "10,5"
pub fn kg(grams: u32) -> String {
    let text = format!("{}.{:03}", grams / KG, grams % KG);
    text.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// "7:30"
pub fn clock(seconds: i64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

// ---------------------------------------------------------------------------
// Progression

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Done,
    /// Done, with repetitions to spare.
    Easy,
    /// Done, at the limit.
    Hard,
    Failed,
    /// Some sets not done but none missed: says nothing about the strength.
    Partial,
}

/// A proposed change: `plan` is the routine if accepted.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    /// Tells it apart, also to remember it was refused: "A:squat".
    pub key: String,
    /// "Squat · seduta A"
    pub title: String,
    pub change: String,
    pub reason: String,
    /// Size of the pair of plates to buy first (already counted in `plan`).
    pub buy: Option<u32>,
    pub plan: Plan,
}

/// What the last sessions with the current plan say (newest first): `Easy` for one
/// easy session, `Done` for completed ones, `Failed` for missed ones, with how many.
fn streak(plan: &Plan, workout: usize, sessions: &[Session], exercise: &str) -> Option<(Outcome, usize)> {
    let outcomes: Vec<_> = sessions
        .iter()
        .filter(|s| !s.light && s.workout == plan.workouts[workout].name)
        .take_while(|s| s.follows(plan, workout, exercise))
        .map(|s| s.outcome(exercise))
        .filter(|&o| o != Outcome::Partial)
        .collect();
    let completed = |o: &&Outcome| matches!(o, Outcome::Done | Outcome::Easy);
    match outcomes.first()? {
        Outcome::Hard => None,
        Outcome::Easy => Some((Outcome::Easy, 1)),
        Outcome::Done => Some((Outcome::Done, outcomes.iter().take_while(completed).count())),
        _ => Some((Outcome::Failed, outcomes.iter().take_while(|&&o| o == Outcome::Failed).count())),
    }
}

/// About 10% less (one repetition less for the body alone), back to the fewest repetitions.
fn lighten(slot: &mut Slot, plates: &[Plates], bars: &[Bar]) {
    let info = slot.info();
    match info.equipment {
        Equipment::Bar(id) => {
            let target = slot.load.saturating_sub(info.total(bars, slot.load) / 20);
            slot.load = loadable(plates, find_bar(bars, id).sleeve)
                .into_iter()
                .filter(|&w| w < slot.load)
                .min_by_key(|w| w.abs_diff(target))
                .unwrap_or(slot.load);
        }
        Equipment::Dumbbells | Equipment::Dumbbell => {
            let less = (slot.load - slot.load / 10) / KG * KG;
            slot.load = if less < slot.load { less } else { slot.load - KG }.max(KG);
        }
        Equipment::Body if slot.load > 0 => slot.load = slot.load.saturating_sub(2 * KG),
        Equipment::Body => {
            slot.reps = slot.reps.saturating_sub(1).max(1);
            return;
        }
    }
    slot.reps = slot.reps.min(info.reps.0);
}

/// More repetitions up to the most, then more weight and back to the fewest.
/// Returns the pair of plates to buy, if needed.
fn heavier(slot: &mut Slot, plates: &mut Vec<Plates>, bars: &[Bar]) -> Option<u32> {
    let info = slot.info();
    if slot.reps < info.reps.1 {
        slot.reps += 1;
        return None;
    }
    if let Some(then) = info.then {
        let then = self::info(then);
        *slot = Slot { exercise: then.id.into(), reps: then.reps.0, load: then.start, ..slot.clone() };
        return None;
    }
    if info.equipment == Equipment::Body && !info.weighted {
        return None;
    }
    slot.reps = info.reps.0;
    let mut buy = None;
    slot.load = match info.equipment {
        Equipment::Bar(id) => {
            // strength: 1 kg per side; the others: the smallest step the plates allow
            let sleeve = find_bar(bars, id).sleeve;
            let least = if info.is_strength() { KG } else { 1 };
            let next = loadable(plates, sleeve).range(slot.load + least..=slot.load + 2 * KG).next().copied();
            next.unwrap_or_else(|| {
                let target = slot.load + KG;
                if let Some(size) = pair_to_buy(plates, sleeve, target) {
                    *plates = with_pair(plates, size);
                    buy = Some(size);
                }
                target
            })
        }
        Equipment::Dumbbells | Equipment::Dumbbell => slot.load + KG,
        Equipment::Body => slot.load + 2 * KG,
    };
    buy
}

/// Sessions of the workout with the exercise.
fn sessions_with(plan: &Plan, workout: usize, sessions: &[Session], exercise: &str) -> usize {
    let name = &plan.workouts[workout].name;
    let with = |s: &&Session| !s.light && s.workout == *name && s.sets.iter().any(|r| r.exercise == exercise);
    sessions.iter().filter(with).count()
}

/// A bigger step: about 5 kg more on a barbell, 2 kg on dumbbells, 2 repetitions on
/// the body. False if not possible (no plates for it, most repetitions already).
fn jump(slot: &mut Slot, plates: &[Plates], bars: &[Bar]) -> bool {
    let info = slot.info();
    let before = slot.clone();
    match info.equipment {
        Equipment::Bar(id) => {
            if let Some(&next) = loadable(plates, find_bar(bars, id).sleeve).range(slot.load + 2 * KG + 500..).next() {
                slot.load = next;
            }
        }
        Equipment::Dumbbells | Equipment::Dumbbell => slot.load += 2 * KG,
        Equipment::Body => slot.reps = (slot.reps + 2).min(info.reps.1),
    }
    *slot != before
}

fn describe(bars: &[Bar], info: &Info, sets: u32, reps: u32, load: u32) -> String {
    format!("{sets}×{} {}", info.reps_text(reps), info.weight(bars, load))
}

/// Changes to propose now, at most one per exercise of each workout. `declined`:
/// keys already refused since the last session.
pub fn suggestions(plan: &Plan, sessions: &[Session], declined: &[String]) -> Vec<Suggestion> {
    let mut found = Vec::new();
    for (w, workout) in plan.workouts.iter().enumerate() {
        for (b, block) in workout.blocks.iter().enumerate() {
            for (i, slot) in block.iter().enumerate() {
                let key = format!("{}:{}", workout.name, slot.exercise);
                if declined.contains(&key) {
                    continue;
                }
                let title = format!("{} · seduta {}", slot.info().name, workout.name);
                let change = rotate(plan, w, sessions, slot)
                    .or_else(|| progress(plan, w, sessions, slot));
                if let Some((new_slot, buy, plates, reason)) = change {
                    let old = slot.info();
                    let new = new_slot.info();
                    let mut plan = plan.clone();
                    plan.plates = plates;
                    let change = if old.id == new.id {
                        format!(
                            "{} → {}",
                            describe(&plan.bars, old, slot.sets, slot.reps, slot.load),
                            describe(&plan.bars, new, new_slot.sets, new_slot.reps, new_slot.load)
                        )
                    } else {
                        format!("{} → {} {}", old.name, new.name, describe(&plan.bars, new, new_slot.sets, new_slot.reps, new_slot.load))
                    };
                    plan.workouts[w].blocks[b][i] = new_slot;
                    found.push(Suggestion { key, title, change, reason, buy, plan });
                }
            }
        }
    }
    found
}

type Change = (Slot, Option<u32>, Vec<Plates>, String);

/// The next variant, after `rotate_after` sessions of the workout with this one.
fn rotate(plan: &Plan, workout: usize, sessions: &[Session], slot: &Slot) -> Option<Change> {
    let at = slot.variants.iter().position(|v| *v == slot.exercise)?;
    let next = &slot.variants[(at + 1) % slot.variants.len()];
    if *next == slot.exercise {
        return None;
    }
    let done = sessions
        .iter()
        .filter(|s| s.workout == plan.workouts[workout].name)
        .take_while(|s| s.sets.iter().any(|r| r.exercise == slot.exercise))
        .count();
    if done < plan.rotate_after as usize {
        return None;
    }
    let info = info(next);
    let new = Slot { exercise: next.clone(), reps: info.reps.0, load: info.start, ..slot.clone() };
    let reason = format!("Fatto per {done} sedute: cambiare ogni tanto stimola i muscoli in modo diverso.");
    Some((new, None, plan.plates.clone(), reason))
}

fn progress(plan: &Plan, workout: usize, sessions: &[Session], slot: &Slot) -> Option<Change> {
    let (outcome, count) = streak(plan, workout, sessions, &slot.exercise)?;
    if count < STREAK && outcome != Outcome::Easy {
        return None;
    }
    let mut new = slot.clone();
    // in turns with an exercise on the other bar: only the plates it leaves
    let mut plates = free_plates(plan, workout, slot);
    let bars = &plan.bars;
    let mut buy = None;
    let reason = match outcome {
        Outcome::Failed => {
            lighten(&mut new, &plates, bars);
            format!("Non completato per {count} sedute di fila: scarica un po' e poi risali.")
        }
        Outcome::Easy if sessions_with(plan, workout, sessions, &slot.exercise) <= CALIBRATION && jump(&mut new, &plates, bars) => {
            "Era facile, e sei ancora all'inizio: salto più grande per trovare in fretta il peso giusto.".to_string()
        }
        Outcome::Easy => {
            buy = heavier(&mut new, &mut plates, bars);
            "L'ultima volta era facile.".to_string()
        }
        _ => {
            buy = heavier(&mut new, &mut plates, bars);
            format!("Completato per {count} sedute di fila.")
        }
    };
    let plates = buy.map_or_else(|| plan.plates.clone(), |size| with_pair(&plan.plates, size));
    if new.exercise != slot.exercise {
        let reason = format!("Ormai le padroneggi: è il momento delle {}.", new.info().name);
        return Some((new, None, plates, reason));
    }
    (new != *slot).then_some((new, buy, plates, reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session of `workout` following `plan`, everything done, then changed by `edit`.
    fn session(plan: &Plan, workout: usize, edit: impl Fn(&mut SetRecord)) -> Session {
        let mut sets = plan.records(workout);
        for s in &mut sets {
            s.reps = Some(s.target_reps);
            edit(s);
        }
        let workout = plan.workouts[workout].name.clone();
        Session { id: "x".into(), profile: 1, workout, started_at: 0, ended_at: 60, light: false, sets, feel: vec![] }
    }

    fn find<'a>(all: &'a [Suggestion], key: &str) -> Option<&'a Suggestion> {
        all.iter().find(|s| s.key == key)
    }

    fn slot<'a>(plan: &'a Plan, workout: usize, exercise: &str) -> &'a Slot {
        plan.workouts[workout].blocks.iter().flatten().find(|s| s.exercise == exercise).unwrap()
    }

    #[test]
    fn plates() {
        let plan = Plan::initial();
        let long = find_bar(&plan.bars, Grip::Heavy);
        // per side: 10, three 5, five 2, five 1; all of them only with room for it
        assert_eq!(loadable(&plan.plates, u32::MAX).last(), Some(&(40 * KG)));
        assert!((0..=40).all(|w| load(&plan.plates, u32::MAX, w * KG).is_some()));
        // what fits on the long bar: the most said, and the thinnest way
        assert!(load(&plan.plates, long.sleeve, 25 * KG).is_some());
        assert!([10, 5, 5, 2, 2, 1].map(|w| typical_thickness(w * KG)).iter().sum::<u32>() <= long.sleeve);
        assert_eq!(load(&plan.plates, long.sleeve, 25 * KG).unwrap(), [10, 5, 5, 5].map(|w| w * KG));
        assert_eq!(most(&plan.plates, &long).0, 27 * KG);
        assert_eq!(load(&plan.plates, long.sleeve, 28 * KG), None);
        // a 5 instead of 2 + 2 + 1: thinner
        assert_eq!(load(&plan.plates, long.sleeve, 15 * KG).unwrap(), [10, 5].map(|w| w * KG));
        // greedy would take the 5 and fail
        let odd = [Plates::new(5 * KG, 2), Plates::new(2 * KG, 6)];
        assert_eq!(load(&odd, u32::MAX, 6 * KG).unwrap(), [2 * KG; 3]);
        // measured plates
        let thin = [Plates { size: 5 * KG, count: 8, thick: 10 }];
        assert_eq!(most(&thin, &long).0, 20 * KG);
    }

    #[test]
    fn every_exercise_is_known() {
        for slot in Plan::initial().workouts.iter().flat_map(|w| w.blocks.iter().flatten()) {
            assert_ne!(slot.info(), &UNKNOWN);
            slot.variants.iter().for_each(|v| assert_ne!(info(v), &UNKNOWN));
        }
    }

    #[test]
    fn sessions_of_the_routine() {
        let plan = Plan::initial();
        let a = plan.records(0);
        let order: Vec<_> = a.iter().map(|s| (s.exercise.as_str(), s.ramp)).collect();
        assert_eq!(&order[..5], [("squat", true), ("squat", true), ("squat", false), ("squat", false), ("squat", false)]);
        // bench warm-up and bench alone, then row and curl in turns: never two in turns
        // on the same bar
        let ex: Vec<_> = a[5..15].iter().map(|s| s.exercise.as_str()).collect();
        assert_eq!(ex, ["bench", "bench", "bench", "bench", "row", "bicep", "row", "bicep", "row", "bicep"]);
        for plan in TEMPLATES.iter().map(|t| Plan::template(t.0)) {
            let blocks = plan.workouts.iter().flat_map(|w| &w.blocks);
            assert!(blocks.filter(|b| b.len() == 2).all(|b| !same_bar(&plan.bars, &b[0], &b[1])));
        }
        // squat warm-up: 50% and 75% of 58 kg
        assert_eq!((a[0].target_load, a[1].target_load), (10 * KG, 17 * KG));
        assert_eq!(a.last().unwrap().rest, 0);
        // both fit in 45 minutes
        assert!((35..=45).contains(&minutes(&a)), "A: {} min", minutes(&a));
        let b = plan.records(1);
        assert!((35..=45).contains(&minutes(&b)), "B: {} min", minutes(&b));
    }

    #[test]
    fn workouts_take_turns() {
        let plan = Plan::initial();
        assert_eq!(plan.next_workout(&[]), 0);
        assert_eq!(plan.next_workout(&[session(&plan, 0, |_| ())]), 1);
        assert_eq!(plan.next_workout(&[session(&plan, 1, |_| ())]), 0);
    }

    #[test]
    fn progress_needs_two_sessions_of_the_same_workout() {
        let plan = Plan::initial();
        let (a, b) = (session(&plan, 0, |_| ()), session(&plan, 1, |_| ()));
        assert!(suggestions(&plan, &[a.clone(), b.clone()], &[]).is_empty());
        let all = suggestions(&plan, &[b.clone(), a.clone(), b, a.clone()], &[]);
        assert_eq!(find(&all, "A:squat").unwrap().change, "3×5 58 kg → 3×5 60 kg");
        assert_eq!(find(&all, "A:row").unwrap().change, "3×8 38 kg → 3×9 38 kg");
        assert_eq!(find(&all, "B:negative").unwrap().change, "3×3 corpo libero → 3×4 corpo libero");
        assert_eq!(find(&all, "B:inv_row").unwrap().change, "2×8 corpo libero → 2×9 corpo libero");
        assert_eq!(find(&all, "B:lunge").unwrap().change, "3×10 per gamba manubri da 10 kg → 3×11 per gamba manubri da 10 kg");
        assert_eq!(all.len(), 9);
        // accepted, it starts over
        let new = find(&all, "A:squat").unwrap().plan.clone();
        assert!(find(&suggestions(&new, &[a.clone(), a], &[]), "A:squat").is_none());
    }

    #[test]
    fn reps_then_weight() {
        let mut plan = Plan::initial();
        plan.workouts[0].blocks[2][1].reps = 12;
        plan.workouts[1].blocks[1][1].reps = 5;
        plan.workouts[1].blocks[2][1].reps = 12;
        let a = session(&plan, 0, |_| ());
        let all = suggestions(&plan, &[a.clone(), a.clone()], &[]);
        assert_eq!(find(&all, "A:bicep").unwrap().change, "3×12 26 kg → 3×10 28 kg");
        let b = session(&plan, 1, |_| ());
        let all = suggestions(&plan, &[b.clone(), b], &[]);
        let negative = find(&all, "B:negative").unwrap();
        assert_eq!(negative.change, "Trazioni negative → Trazioni 3×3 corpo libero");
        // the inverted row can only get harder by lowering the bar
        assert!(find(&all, "B:inv_row").is_none());
        let mut pullups = negative.plan.clone();
        pullups.workouts[1].blocks[1][1].reps = 8;
        let b = session(&pullups, 1, |_| ());
        let all = suggestions(&pullups, &[b.clone(), b], &[]);
        assert_eq!(find(&all, "B:pullup").unwrap().change, "3×8 corpo libero → 3×3 +2 kg");
        // with half-kilo plates the step is smaller
        plan.plates.push(Plates::new(500, 2));
        let all = suggestions(&plan, &[a.clone(), a], &[]);
        assert_eq!(find(&all, "A:bicep").unwrap().change, "3×12 26 kg → 3×10 27 kg");
        assert_eq!(find(&all, "A:squat").unwrap().change, "3×5 58 kg → 3×5 60 kg");
    }

    #[test]
    fn plates_to_buy() {
        let mut plan = Plan::initial();
        // the long bar is full: two 20 kg plates make room
        plan.workouts[0].blocks[0][0].load = 27 * KG;
        let a = session(&plan, 0, |_| ());
        let all = suggestions(&plan, &[a.clone(), a], &[]);
        let squat = find(&all, "A:squat").unwrap();
        assert_eq!(squat.buy, Some(20 * KG));
        assert_eq!(squat.change, "3×5 62 kg → 3×5 64 kg");
        assert!(load(&squat.plan.plates, 130, 28 * KG).is_some());
        // row and curl in turns share the plates: the curl gets what the row leaves
        let mut plan = Plan::initial();
        plan.plates = vec![Plates::new(10 * KG, 2), Plates::new(5 * KG, 4), Plates::new(KG, 4)];
        let block = &mut plan.workouts[0].blocks[2];
        block[0].load = 20 * KG; // row: 10 + 5 + 5
        (block[1].load, block[1].reps) = (6 * KG, 12); // curl: 5 + 1, then 7
        let a = session(&plan, 0, |_| ());
        let all = suggestions(&plan, &[a.clone(), a], &[]);
        assert_eq!(find(&all, "A:bicep").unwrap().buy, Some(5 * KG));
        // done alone, 5 + 1 + 1 would do
        plan.workouts[0].blocks[2].remove(0);
        let a = session(&plan, 0, |_| ());
        assert_eq!(find(&suggestions(&plan, &[a.clone(), a], &[]), "A:bicep").unwrap().buy, None);
    }

    #[test]
    fn barbells_chosen_by_kind() {
        let straight = |kg| Bar::new(BarKind::Straight, kg * KG);
        let curl = |kg| Bar::new(BarKind::Curl, kg * KG);
        // as at home: heavy on the 8 kg one, curl and military on the 6 kg one
        let home = default_bars();
        assert_eq!(bar_index(&home, Grip::Heavy), Some(0));
        assert_eq!((bar_index(&home, Grip::Curl), bar_index(&home, Grip::Light)), (Some(1), Some(1)));
        assert_eq!(home, [straight(8), curl(6)]);
        // were the 6 kg one straight: the same
        let bent = [straight(8), straight(6)];
        assert_eq!((bar_index(&bent, Grip::Heavy), bar_index(&bent, Grip::Curl), bar_index(&bent, Grip::Light)), (Some(0), Some(1), Some(1)));
        // a 20 kg straight bar with more room bought: heavy lifts on it
        let mut more = vec![straight(8), curl(6), straight(20)];
        more[2].sleeve = 300;
        assert_eq!(bar_index(&more, Grip::Heavy), Some(2));
        // only a curl bar: nothing for the squat
        assert_eq!(bar_index(&[curl(7)], Grip::Heavy), None);
        assert_eq!(find_bar(&[curl(7)], Grip::Heavy).weight, 0);
        // one bar only: row and curl can no longer go in turns
        let mut plan = Plan::initial();
        plan.bars = vec![straight(8)];
        plan.untangle();
        assert!(plan.workouts[0].blocks.iter().all(|b| b.len() == 1));
        // saved before kinds: straight
        let old: Vec<Bar> = serde_json::from_str(r#"[{"id":"lungo","weight":8000,"sleeve":130}]"#).unwrap();
        assert_eq!(old, [straight(8)]);
    }

    #[test]
    fn workout_b_needs_no_plate_changes() {
        // the bar of each exercise only gets lighter, or another bar is used
        for plan in TEMPLATES.iter().map(|t| Plan::template(t.0)) {
            for workout in &plan.workouts {
                let mut last: BTreeMap<usize, u32> = BTreeMap::new();
                for block in &workout.blocks {
                    for slot in block {
                        if let Some(id) = bar_of(&plan.bars, slot) {
                            if let Some(&before) = last.get(&id) {
                                assert!(slot.load <= before, "{}: {} after {before}", workout.name, slot.exercise);
                            }
                            last.insert(id, slot.load);
                        }
                    }
                    assert!(block.len() < 2 || !same_bar(&plan.bars, &block[0], &block[1]));
                }
            }
        }
    }

    #[test]
    fn failures_and_partial_sessions() {
        let plan = Plan::initial();
        let failed = session(&plan, 0, |s| if s.exercise == "bench" && !s.ramp { s.reps = Some(3) });
        let skipped = session(&plan, 0, |s| if s.exercise != "squat" { s.reps = None });
        let ok = session(&plan, 0, |_| ());
        // a partial session neither counts nor breaks the streak
        let all = suggestions(&plan, &[failed.clone(), skipped.clone(), failed.clone()], &[]);
        assert_eq!(find(&all, "A:bench").unwrap().change, "3×5 48 kg → 3×5 44 kg");
        assert!(find(&all, "A:squat").is_some());
        assert!(find(&suggestions(&plan, &[ok.clone(), failed], &[]), "A:bench").is_none());
        // a skipped warm-up changes nothing
        let no_ramp = session(&plan, 0, |s| if s.ramp { s.reps = None });
        assert!(find(&suggestions(&plan, &[no_ramp, ok], &[]), "A:squat").is_some());
    }

    #[test]
    fn how_it_felt() {
        let mut plan = Plan::initial();
        plan.workouts[0].blocks[0][0].load = 15 * KG;
        let rate = |rating| {
            let mut s = session(&plan, 0, |_| ());
            s.feel = vec![Feel { exercise: "squat".into(), rating }];
            s
        };
        let squat = |sessions: &[Session]| {
            find(&suggestions(&plan, sessions, &[]), "A:squat").map(|s| s.reason.clone())
        };
        // easy: one session is enough; at the beginning, a bigger step
        assert!(squat(&[rate(Rating::Easy)]).unwrap().starts_with("Era facile, e sei ancora all'inizio"));
        let easy = find(&suggestions(&plan, &[rate(Rating::Easy)], &[]), "A:squat").unwrap().change.clone();
        assert_eq!(easy, "3×5 38 kg → 3×5 44 kg");
        let later = [rate(Rating::Easy), rate(Rating::Right), rate(Rating::Right), rate(Rating::Right)];
        assert_eq!(squat(&later).unwrap(), "L'ultima volta era facile.");
        assert!(squat(&[rate(Rating::Right)]).is_none());
        assert!(squat(&[rate(Rating::Right), rate(Rating::Easy)]).is_some());
        // at the limit: stay there, even after completed sessions
        assert!(squat(&[rate(Rating::Hard), rate(Rating::Right), rate(Rating::Right)]).is_none());
        assert!(squat(&[rate(Rating::Right), rate(Rating::Hard)]).is_none());
        // a missed set counts as missed, whatever the rating
        let mut failed = rate(Rating::Easy);
        failed.sets.iter_mut().filter(|s| s.exercise == "squat" && !s.ramp).for_each(|s| s.reps = Some(4));
        assert!(squat(&[failed.clone(), failed]).unwrap().starts_with("Non completato"));
    }

    #[test]
    fn rating_what_was_done() {
        let plan = Plan::initial();
        // deadlift: only its first set; military: only skipped sets
        let mut first = true;
        let mut s = session(&plan, 1, |_| ());
        for set in s.sets.iter_mut().filter(|s| !s.ramp) {
            if set.exercise == "military" || (set.exercise == "deadlift" && !std::mem::take(&mut first)) {
                set.reps = None;
            }
        }
        assert_eq!(ratable(&s.sets), ["deadlift", "negative", "lunge", "inv_row"]);
        // only the warm-up done
        s.sets.iter_mut().filter(|s| !s.ramp).for_each(|s| s.reps = None);
        assert!(ratable(&s.sets).is_empty());

        rate(&mut s.feel, "deadlift", Rating::Easy);
        rate(&mut s.feel, "lunge", Rating::Right);
        rate(&mut s.feel, "deadlift", Rating::Hard);
        assert_eq!((s.rating("deadlift"), s.rating("lunge"), s.feel.len()), (Some(Rating::Hard), Some(Rating::Right), 2));
    }

    #[test]
    fn templates() {
        for (id, _, _) in TEMPLATES {
            let plan = Plan::template(id);
            for w in 0..plan.workouts.len() {
                let m = minutes(&plan.records(w));
                assert!((25..=45).contains(&m), "{id} {w}: {m} min");
            }
            for slot in plan.workouts.iter().flat_map(|w| w.blocks.iter().flatten()) {
                assert_ne!(slot.info(), &UNKNOWN, "{id}: {}", slot.exercise);
                // what the plates allow
                if let Equipment::Bar(id) = slot.info().equipment {
                    assert!(load(&plan.plates, find_bar(&plan.bars, id).sleeve, slot.load).is_some());
                }
            }
        }
        let beginner = Plan::template("principiante");
        assert_eq!(slot(&beginner, 0, "squat").load, 5 * KG);
        assert_eq!(beginner.records(0)[0].target_load, 0, "warm-up with the empty bar");
        let young = Plan::template("ragazzi");
        // no barbell, no fixed heavy sets of 5
        for s in young.workouts.iter().flat_map(|w| w.blocks.iter().flatten()) {
            assert!(!matches!(s.info().equipment, Equipment::Bar(_)) && !s.info().is_strength(), "{}", s.exercise);
        }
        assert_eq!(info("goblet").weight(&[], 6 * KG), "manubrio da 6 kg");
        assert_eq!(info("goblet").total(&[], 6 * KG), 6 * KG);
    }

    #[test]
    fn variants_take_turns() {
        let plan = Plan::initial();
        let a = session(&plan, 0, |_| ());
        let b = session(&plan, 1, |_| ());
        let six: Vec<_> = (0..6).flat_map(|_| [b.clone(), a.clone()]).collect();
        let all = suggestions(&plan, &six, &[]);
        let curl = find(&all, "A:bicep").unwrap();
        assert_eq!(curl.change, "Bicep → Curl manubri 3×10 manubri da 10 kg");
        assert_eq!(slot(&curl.plan, 0, "db_curl").sets, 3);
        assert_eq!(find(&all, "B:lunge").unwrap().change, "Affondi → Stacco rumeno 3×8 48 kg");
        assert!(find(&suggestions(&plan, &six[..10], &[]), "A:bicep").unwrap().change.contains("3×11"));
        // refused, it waits for the next session
        assert!(find(&suggestions(&plan, &six, &["A:bicep".into()]), "A:bicep").is_none());
    }

    #[test]
    fn light_session() {
        let plan = Plan::initial();
        let light = plan.light();
        assert_eq!(slot(&light, 0, "squat").load, 22 * KG);
        assert_eq!(slot(&light, 1, "lunge").load, 9 * KG);
        assert_eq!(slot(&light, 1, "negative").reps, 2);
        let ok = session(&plan, 0, |_| ());
        let mut easy = session(&light, 0, |_| ());
        easy.light = true;
        assert!(find(&suggestions(&plan, &[ok.clone(), easy, ok], &[]), "A:squat").is_some());
    }

    #[test]
    fn numbers() {
        let plan = Plan::initial();
        // squat only: warm-up 5×28 and 3×42, then 3×5×58
        let squat = session(&plan, 0, |s| if s.exercise != "squat" { s.reps = None });
        assert_eq!(squat.volume(&plan.bars), (5 * 28 + 3 * 42 + 15 * 58) * 1000);
        assert_eq!(kg(58 * KG), "58");
        assert_eq!(kg(10_500), "10,5");
        assert_eq!(clock(450), "7:30");
    }

    #[test]
    fn routine_saved_before_untangled() {
        let mut old = Plan::initial();
        let a = &mut old.workouts[0];
        a.blocks = vec![
            a.blocks[0].clone(),
            vec![Slot::new("bench", 3, 5, 22, 90, &[]), Slot::new("row", 3, 9, 16, 90, &[])],
            vec![Slot::new("hammer", 3, 11, 12, 75, &["bicep", "db_curl", "hammer"])],
        ];
        let b = old.workouts[1].clone();
        old.untangle();
        let a = &old.workouts[0].blocks;
        assert_eq!(a.len(), 3);
        // the bench keeps its weight, with a longer pause now that it is alone
        assert_eq!((a[1].len(), a[1][0].load, a[1][0].rest), (1, 22 * KG, LONE_STRENGTH_REST));
        let pair: Vec<_> = a[2].iter().map(|s| (s.exercise.as_str(), s.reps, s.load)).collect();
        assert_eq!(pair, [("row", 9, 16 * KG), ("hammer", 11, 12 * KG)]);
        assert_eq!(old.workouts[1], b);
        // nobody to go with: alone after
        let mut two = Plan::initial();
        two.workouts[0].blocks = vec![vec![Slot::new("squat", 3, 5, 25, 150, &[]), Slot::new("bench", 3, 5, 20, 90, &[])]];
        two.untangle();
        assert_eq!(two.workouts[0].blocks.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);
    }

    #[test]
    fn time_left_and_spent() {
        let plan = Plan::initial();
        let mut s = session(&plan, 0, |_| ());
        let all = seconds_left(&s.sets, 0, false);
        assert_eq!(all.div_ceil(60), minutes(&s.sets));
        assert!(seconds_left(&s.sets, 1, true) < all - WARMUP_TIME);
        assert_eq!(seconds_left(&s.sets, s.sets.len(), true), 0);
        // without the times of the sets
        assert_eq!(s.minutes_on("squat"), None);
        // squat from 0 to 10 minutes, then bench at 12 and 14 (the rest skipped)
        s.started_at = 0;
        let squat: Vec<_> = (0..s.sets.len()).filter(|&i| s.sets[i].exercise == "squat").collect();
        for (n, &i) in squat.iter().enumerate() {
            s.sets[i].at = Some(120 * (n as i64 + 1));
        }
        let bench = squat.last().unwrap() + 1;
        s.sets[bench].at = Some(720);
        s.sets[bench + 1].at = Some(840);
        assert_eq!(s.minutes_on("squat"), Some(10));
        assert_eq!(s.minutes_on("bench"), Some(4));
        assert_eq!(s.minutes_on("row"), None);
    }
}
