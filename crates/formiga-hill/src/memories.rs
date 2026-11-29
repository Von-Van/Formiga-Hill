//! What Hill remembers of each colony it has hosted: the stories finished, the souvenirs kept, how
//! often it has visited. Hill's own record, kept in Hill's own data folder and keyed by the one-way
//! colony id Desktop sends, so Hill never learns more about a colony than the trip told it.
//!
//! Nothing here is a debt. A colony that stays away for a year comes back to everything it left.

use crate::hilltop::{Arrangement, Standing};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The book's format. Version 2 can keep something planted or built on the Hilltop, and growing
/// things lifted into the satchel; a version 1 book reads as it was, everything on its Hilltop
/// fully grown. A Hill older than the book leaves it just as it is and writes nothing, so going
/// back to the newer Hill finds everything there.
const VERSION: u32 = 2;
const MAX_BYTES: u64 = 1024 * 1024;
const FILE: &str = "memories.json";
/// The book as it was at the start of the last visit, to go back to if the book itself is ever
/// unreadable.
const LAST_GOOD: &str = "memories.json.last-good";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ColonyMemories {
    /// Stories finished, as `<package id>/<story id>`.
    #[serde(default)]
    pub stories: BTreeSet<String>,
    /// Souvenirs kept, in the order they were found.
    #[serde(default)]
    pub souvenirs: Vec<String>,
    #[serde(default)]
    pub visits: u32,
    /// When the train last pulled in with this colony, in seconds since 1970: only for letting
    /// go of the colonies seen least lately, should the book ever grow too big to read back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_arrived: Option<i64>,
    /// The quickest each traveller has found everyone at hide-and-seek, in seconds, by its
    /// Desktop id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quickest_seekers: BTreeMap<String, f32>,
    /// The quickest each traveller has hopped the sack race, in seconds, by its Desktop id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quickest_racers: BTreeMap<String, f32>,
    /// The highest each traveller has sent the high striker's puck, from 0 to 1 (the bell), by
    /// its Desktop id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub highest_strikes: BTreeMap<String, f32>,
    /// Every find the colony has brought home from the Woods, by id: its journal.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub finds: BTreeMap<String, FindRecord>,
    /// Finds brought home and not yet placed on the Hilltop, and how many of each.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub satchel: BTreeMap<String, u32>,
    /// What stands on each of the Hilltop's spots.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hilltop: Arrangement,
    /// Growing things lifted from the Hilltop into the satchel, each as far as it had grown, to
    /// be planted again just as they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifted: Vec<Standing>,
    /// Outings to the Woods, all told and by each traveller's Desktop id.
    #[serde(default)]
    pub outings: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outings_by: BTreeMap<String, u32>,
    /// Outings in a row that turned up nothing new: after a couple, the Woods makes sure.
    #[serde(default)]
    pub drought: u32,
    /// Every kind of fish the colony has caught at the pool, by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fish: BTreeMap<String, FishRecord>,
    #[serde(default)]
    pub fishing_trips: u32,
    /// Trips in a row that caught no new kind of fish.
    #[serde(default)]
    pub fish_drought: u32,
    /// How many times the colony has seen off the Cursor Sovereign.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sovereign_bested: u32,
    /// Every kind of bug the colony has caught in the meadow, by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bugs: BTreeMap<String, BugRecord>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bug_hunts: u32,
    /// Hunts in a row that caught no new kind of bug.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bug_drought: u32,
    /// Forays to the hedgerow, all told and by each traveller's Desktop id.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub forays: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forays_by: BTreeMap<String, u32>,
    /// Forays in a row that brought home nothing new to the journal.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub forage_drought: u32,
    /// The most rings each traveller has rung in one turn at hoopla, by its Desktop id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub most_rings: BTreeMap<String, u32>,
    /// How many tugs-of-war each traveller has been on the winning side of, by its Desktop id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tug_wins: BTreeMap<String, u32>,
    /// Expeditions into the Woods, all told and by each traveller's Desktop id.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub expeditions: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expeditions_by: BTreeMap<String, u32>,
    /// The furthest into the Woods any expedition has gone, and who got there first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub furthest: Option<Furthest>,
    /// The places only an expedition reaches that the colony has been to, by their ids on the
    /// map, so the map shows them from then on.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub far_places: BTreeSet<String>,
    /// Visits to the far places in a row that brought home nothing new from afar.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub far_drought: u32,
    /// Adventures played, by `<package id>/<adventure id>`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub adventures: BTreeMap<String, AdventureRecord>,
    /// The latest expeditions' pages in the journal, the latest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expedition_pages: Vec<ExpeditionPage>,
    /// Scavenges along the old track, all told and by each traveller's Desktop id.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scavenges: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scavenges_by: BTreeMap<String, u32>,
    /// Scavenges in a row that brought nothing new home.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scavenge_drought: u32,
    /// Torn treasure maps held, not yet followed to their chest; and how many have ever turned up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub maps: Vec<TreasureMap>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub maps_found: u32,
    /// Treasure hunts set off on, and the chests dug up at the end of them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub treasure_hunts: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub chests: u32,
    /// Chests in a row that held nothing new.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub chest_drought: u32,
}

/// A torn treasure map the colony holds, not yet followed to its chest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreasureMap {
    /// Which map it is: the same one always sketches the same route (see `track::routes`).
    pub seed: u64,
    /// Who found it, by Desktop id.
    pub found_by: String,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// How many expeditions' pages the journal keeps, the oldest giving way; the journal says so once
/// any have.
pub const PAGES_KEPT: usize = 40;

/// The furthest into the Woods an expedition has gone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Furthest {
    /// Where, by its id on the map.
    pub place: String,
    /// How far in that is: the edge of the Woods is nought.
    pub depth: u8,
    /// Who got there, by Desktop id.
    pub party: Vec<String>,
}

/// One expedition's page in the journal: the way it went, who came, and what came home.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExpeditionPage {
    /// Every place it went, in order, by their ids on the map.
    pub route: Vec<String>,
    /// Where it stopped to play, or rest, in order.
    pub stops: Vec<String>,
    /// Who came, by Desktop id; the first led the way.
    pub party: Vec<String>,
    /// What came home in the basket, each with who found it.
    pub found: Vec<(String, String)>,
    /// Fish and bugs caught on the way, and let go.
    pub caught: Vec<String>,
    /// How the party stood with each other as they went, in Desktop's word for it: kept from a
    /// trip of travel version 8 or later, and only for what is worth saying.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standings: Vec<KeptStanding>,
}

/// How two of an expedition's party stood with each other then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptStanding {
    /// The two, by Desktop id, lower first.
    pub a: String,
    pub b: String,
    pub standing: formiga_travel::Standing,
    /// For a one-sided standing, which of the two felt it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt_by: Option<String>,
}

impl KeptStanding {
    /// How each pair of `party` stands just now, as the journal keeps it: plain politeness is not
    /// worth a line, and a trip from before travel version 8 has nothing to keep.
    pub fn among(cast: &crate::cast::Cast, party: &[u64]) -> Vec<Self> {
        let mut kept = Vec::new();
        for (index, &one) in party.iter().enumerate() {
            for &other in &party[index + 1..] {
                let Some((standing, felt_by)) = cast.standing(one, other) else {
                    continue;
                };
                if standing == formiga_travel::Standing::Polite {
                    continue;
                }
                let (a, b) = (one.min(other), one.max(other));
                kept.push(Self {
                    a: a.to_string(),
                    b: b.to_string(),
                    standing,
                    felt_by: felt_by.map(|who| who.to_string()),
                });
            }
        }
        kept
    }

    /// The line the journal reads, in the past tense, from the side of whoever felt a one-sided
    /// standing; `who` names a traveller by its id.
    pub fn said(&self, who: &dyn Fn(&str) -> String) -> Option<String> {
        let (one, other) = match &self.felt_by {
            Some(felt) if *felt == self.b => (&self.b, &self.a),
            _ => (&self.a, &self.b),
        };
        crate::cast::said(self.standing, &who(one), &who(other), true)
    }
}

/// An expedition coming home: what `Memories::back_from_the_expedition` keeps of it.
#[derive(Debug, Default)]
pub struct Homecoming<'a> {
    /// Who came, by Desktop id; the first led the way.
    pub party: &'a [u64],
    /// Every place it went, in order, and where it stopped, by their ids on the map.
    pub route: &'a [&'a str],
    pub stops: &'a [&'a str],
    /// The furthest place it reached, and how far in that is.
    pub furthest: (&'a str, u8),
    /// The places only an expedition reaches that it went to.
    pub far: &'a [&'a str],
    /// What came home in the basket, each with who found it.
    pub found: &'a [(&'a str, u64)],
    /// Fish landed and bugs caught on the way, each with its size and who caught it.
    pub fish: &'a [(&'a str, f32, u64)],
    pub bugs: &'a [(&'a str, f32, u64)],
    /// Torn maps found on the way, by who found each.
    pub maps: &'a [u64],
    /// How the party stood with each other as they went.
    pub standings: &'a [KeptStanding],
}

/// An adventure coming home: what `Memories::back_from_an_adventure` keeps of it.
#[derive(Debug, Default)]
pub struct AdventureHome<'a> {
    /// The adventure, as `<package id>/<adventure id>`.
    pub adventure: &'a str,
    /// Whether one of its endings was reached.
    pub finished: bool,
    pub found: &'a [(&'a str, u64)],
    pub fish: &'a [(&'a str, f32, u64)],
    pub bugs: &'a [(&'a str, f32, u64)],
    pub maps: &'a [u64],
}

/// How often an adventure has been set off on, and finished.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AdventureRecord {
    #[serde(default)]
    pub played: u32,
    #[serde(default)]
    pub finished: u32,
}

/// One kind of fish in the journal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FishRecord {
    /// How many have been landed, and let go again.
    pub count: u32,
    /// The longest landed, in centimetres.
    pub longest: f32,
    /// Who was fishing when the first was landed, by Desktop id.
    pub first_by: String,
}

/// One kind of bug in the journal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BugRecord {
    /// How many have been caught, and let go again.
    pub count: u32,
    /// The biggest caught, in millimetres across.
    pub biggest: f32,
    /// Who had the net when the first was caught, by Desktop id.
    pub first_by: String,
}

/// What a fishing trip or a bug hunt brought: kinds caught for the first time, kinds caught
/// longer or bigger than ever before, and finds that came home and are new to the journal.
#[derive(Debug, Default, PartialEq)]
pub struct Haul {
    pub new_kinds: Vec<&'static str>,
    pub longest_yet: Vec<&'static str>,
    pub new_finds: Vec<&'static str>,
}

/// One find in the journal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindRecord {
    /// How many have been brought home.
    pub count: u32,
    /// Who led the outing that first found one, by Desktop id.
    pub first_by: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Book {
    version: u32,
    #[serde(default)]
    colonies: BTreeMap<String, ColonyMemories>,
}

/// The book as it is written: the same as `Book`, borrowing the colonies rather than copying
/// every one of them each time anything is kept.
#[derive(Serialize)]
struct Written<'a> {
    version: u32,
    colonies: &'a BTreeMap<String, ColonyMemories>,
}

/// The memories of one colony, and where to keep them.
pub struct Memories {
    path: Option<PathBuf>,
    colony: String,
    book: Book,
    trouble: Option<Trouble>,
}

/// Something that went wrong with the book when it was opened, for the notice board to tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The book couldn't be read: it is set aside, and the copy from the start of the last visit
    /// taken up in its place.
    WentBack,
    /// The book couldn't be read and there was no good copy to go back to: it is set aside, and a
    /// fresh one begun.
    StartedAfresh,
    /// The book, or the only copy to go back to, was kept by a newer Hill: both are left just as
    /// they are, and nothing is written this visit.
    Newer,
}

/// What was found where the book is kept.
enum Found {
    Missing,
    Good(Book),
    Newer,
    Unreadable,
}

impl Memories {
    /// Hill's data folder: `FORMIGA_HILL_DATA_DIR` if set (for development, as Desktop's
    /// `FORMIGA_DATA_DIR` is), otherwise the platform's usual place.
    pub fn folder() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("FORMIGA_HILL_DATA_DIR").filter(|dir| !dir.is_empty()) {
            return Some(PathBuf::from(dir));
        }
        directories::ProjectDirs::from("com", "Formiga", "Formiga Hill")
            .map(|dirs| dirs.data_dir().to_owned())
    }

    /// Opens the memories kept in `folder` for `colony`. A missing file starts a fresh book. An
    /// unreadable one is set aside, never overwritten, and the copy kept at the start of the last
    /// visit taken up instead, if there is one. A book from a newer Hill is left alone, and
    /// nothing is written to it. Either way the notice board says so: nothing is lost in silence.
    pub fn open(folder: Option<&Path>, colony: &str) -> Self {
        let mut memories = Self {
            path: folder.map(|folder| folder.join(FILE)),
            colony: colony.to_owned(),
            book: Book::default(),
            trouble: None,
        };
        let (Some(folder), Some(path)) = (folder, memories.path.clone()) else {
            return memories;
        };
        let last_good = folder.join(LAST_GOOD);
        match find(&path) {
            Found::Missing => {}
            Found::Good(mut book) => {
                // The copy is written as the book itself is, so it can always be read back too.
                if let Err(error) = write(&last_good, &mut book, colony) {
                    eprintln!("formiga-hill: could not keep a copy of the memories: {error}");
                }
                memories.book = book;
            }
            Found::Newer => {
                memories.path = None;
                memories.trouble = Some(Trouble::Newer);
            }
            Found::Unreadable => match find(&last_good) {
                // The only copy to go back to is a newer Hill's, which this one cannot read:
                // leave the book and the copy just as they are, for the newer Hill to go back to.
                Found::Newer => {
                    memories.path = None;
                    memories.trouble = Some(Trouble::Newer);
                }
                found => {
                    // Keep what was there for whoever wants to look at it.
                    let _ = fs::rename(&path, set_aside(&path));
                    if let Found::Good(book) = found {
                        memories.book = book;
                        memories.trouble = Some(Trouble::WentBack);
                        memories.keep();
                    } else {
                        memories.trouble = Some(Trouble::StartedAfresh);
                    }
                }
            },
        }
        memories
    }

    /// Reads the memories kept in `folder` for `colony` only to look at them, as a picture drawn
    /// without a window does. Nothing is written, set aside or copied, so a visit going on in a
    /// window keeps its copy from the start of that visit. A book that can't be read looks empty.
    pub fn look(folder: Option<&Path>, colony: &str) -> Self {
        let book = match folder.map(|folder| find(&folder.join(FILE))) {
            Some(Found::Good(book)) => book,
            _ => Book::default(),
        };
        Self {
            path: None,
            colony: colony.to_owned(),
            book,
            trouble: None,
        }
    }

    /// What went wrong with the book on opening it, if anything.
    pub fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub fn colony(&self) -> &ColonyMemories {
        static EMPTY: std::sync::OnceLock<ColonyMemories> = std::sync::OnceLock::new();
        self.book
            .colonies
            .get(&self.colony)
            .unwrap_or_else(|| EMPTY.get_or_init(ColonyMemories::default))
    }

    fn colony_mut(&mut self) -> &mut ColonyMemories {
        self.book.colonies.entry(self.colony.clone()).or_default()
    }

    /// Remembers the train arriving: another visit, and everything planted on the Hilltop grows a
    /// stage. Says what has grown, as it is now, spot by spot.
    pub fn arrived(&mut self) -> Vec<(u8, Standing)> {
        let colony = self.colony_mut();
        colony.visits += 1;
        colony.last_arrived = Some(time::OffsetDateTime::now_utc().unix_timestamp());
        let mut grown = Vec::new();
        for (spot, standing) in &mut colony.hilltop {
            if standing.grow() {
                grown.push((*spot, standing.clone()));
            }
        }
        self.keep();
        grown
    }

    /// Remembers a story finished and whatever souvenirs it gave.
    pub fn finished(&mut self, story: String, souvenirs: &[String]) {
        let colony = self.colony_mut();
        colony.stories.insert(story);
        for souvenir in souvenirs {
            if !colony.souvenirs.contains(souvenir) {
                colony.souvenirs.push(souvenir.clone());
            }
        }
        self.keep();
    }

    /// Remembers a game of hide-and-seek in which `seeker` found everyone in `seconds`, and gives
    /// the Fairground's ticket the first time a game is seen through. Says whether it was that
    /// seeker's quickest yet.
    pub fn found_everyone(&mut self, seeker: u64, seconds: f32) -> bool {
        let colony = self.colony_mut();
        let best = colony
            .quickest_seekers
            .entry(seeker.to_string())
            .or_insert(f32::MAX);
        let quickest = seconds < *best;
        if quickest {
            *best = seconds;
        }
        let ticket = crate::story::souvenirs::FAIR_TICKET;
        if !colony.souvenirs.iter().any(|kept| kept == ticket) {
            colony.souvenirs.push(ticket.to_owned());
        }
        self.keep();
        quickest
    }

    /// Remembers a sack race seen through: each racer's time, by its Desktop id, and the rosette
    /// the first time. Says who beat a time of its own from an earlier race.
    pub fn raced(&mut self, times: &[(u64, f32)]) -> Vec<u64> {
        let colony = self.colony_mut();
        let mut quicker = Vec::new();
        for (id, seconds) in times {
            let best = colony
                .quickest_racers
                .entry(id.to_string())
                .or_insert(f32::MAX);
            if *seconds < *best {
                if *best < f32::MAX {
                    quicker.push(*id);
                }
                *best = *seconds;
            }
        }
        keep_souvenir(colony, crate::story::souvenirs::RACE_ROSETTE);
        self.keep();
        quicker
    }

    /// Remembers a game at the high striker seen through: how high each player sent the puck, by
    /// its Desktop id, and the bell the first time. Says who beat a swing of its own from an
    /// earlier game.
    pub fn struck(&mut self, heights: &[(u64, f32)]) -> Vec<u64> {
        let colony = self.colony_mut();
        let mut higher = Vec::new();
        for (id, height) in heights {
            match colony.highest_strikes.get_mut(&id.to_string()) {
                Some(best) if *height > *best => {
                    *best = *height;
                    higher.push(*id);
                }
                Some(_) => {}
                None => {
                    colony.highest_strikes.insert(id.to_string(), *height);
                }
            }
        }
        keep_souvenir(colony, crate::story::souvenirs::STRIKER_BELL);
        self.keep();
        higher
    }

    /// Remembers a game of hoopla seen through: how many rings each player rang in its turn, by
    /// its Desktop id, and the little teddy the first time. Says who beat a turn of its own from
    /// an earlier game.
    pub fn hooped(&mut self, rings: &[(u64, u32)]) -> Vec<u64> {
        let colony = self.colony_mut();
        let mut more = Vec::new();
        for (id, rung) in rings {
            match colony.most_rings.get_mut(&id.to_string()) {
                Some(best) if *rung > *best => {
                    *best = *rung;
                    more.push(*id);
                }
                Some(_) => {}
                None => {
                    colony.most_rings.insert(id.to_string(), *rung);
                }
            }
        }
        keep_souvenir(colony, crate::story::souvenirs::HOOPLA_TEDDY);
        self.keep();
        more
    }

    /// Remembers a tug-of-war pulled to the end: a win for each of `winners`, by its Desktop id,
    /// and the knot of rope the first time.
    pub fn tugged(&mut self, winners: &[u64]) {
        let colony = self.colony_mut();
        for id in winners {
            *colony.tug_wins.entry(id.to_string()).or_default() += 1;
        }
        keep_souvenir(colony, crate::story::souvenirs::TUG_ROPE);
        self.keep();
    }

    /// Remembers an outing to the Woods: who went, and what came home in the basket, which goes
    /// into the journal and the satchel. Says which finds were new.
    pub fn back_from_the_woods(&mut self, party: &[u64], basket: &[&str]) -> Vec<&'static str> {
        let colony = self.colony_mut();
        colony.outings += 1;
        for id in party {
            *colony.outings_by.entry(id.to_string()).or_default() += 1;
        }
        let new = keep_finds(colony, party, basket);
        colony.drought = if new.is_empty() {
            colony.drought + 1
        } else {
            0
        };
        self.keep();
        new
    }

    /// Remembers a fishing trip: the fish landed and their lengths go into the journal (they were
    /// let go), and anything that snagged into the journal and the satchel.
    pub fn back_from_fishing(
        &mut self,
        party: &[u64],
        creel: &[(&str, f32)],
        snagged: &[&str],
    ) -> Haul {
        let colony = self.colony_mut();
        colony.fishing_trips += 1;
        let angler = party.first().map(u64::to_string).unwrap_or_default();
        let mut haul = Haul::default();
        for (id, length) in creel {
            let Some(fish) = crate::fishing::fish::fish(id) else {
                continue;
            };
            let record = colony.fish.entry(fish.id.to_owned()).or_default();
            if record.count == 0 {
                record.first_by.clone_from(&angler);
                haul.new_kinds.push(fish.id);
            } else if *length > record.longest && !haul.longest_yet.contains(&fish.id) {
                haul.longest_yet.push(fish.id);
            }
            record.count += 1;
            record.longest = record.longest.max(*length);
        }
        colony.fish_drought = if haul.new_kinds.is_empty() {
            colony.fish_drought + 1
        } else {
            0
        };
        haul.new_finds = keep_finds(colony, party, snagged);
        self.keep();
        haul
    }

    /// Remembers a bug hunt: the bugs caught and their sizes go into the journal (they were let
    /// go), and anything else the net brought up into the journal and the satchel.
    pub fn back_from_the_meadow(
        &mut self,
        party: &[u64],
        jar: &[(&str, f32)],
        netted: &[&str],
    ) -> Haul {
        let colony = self.colony_mut();
        colony.bug_hunts += 1;
        let netter = party.first().map(u64::to_string).unwrap_or_default();
        let mut haul = Haul::default();
        for (id, size) in jar {
            let Some(bug) = crate::meadow::bugs::bug(id) else {
                continue;
            };
            let record = colony.bugs.entry(bug.id.to_owned()).or_default();
            if record.count == 0 {
                record.first_by.clone_from(&netter);
                haul.new_kinds.push(bug.id);
            } else if *size > record.biggest && !haul.longest_yet.contains(&bug.id) {
                haul.longest_yet.push(bug.id);
            }
            record.count += 1;
            record.biggest = record.biggest.max(*size);
        }
        colony.bug_drought = if haul.new_kinds.is_empty() {
            colony.bug_drought + 1
        } else {
            0
        };
        haul.new_finds = keep_finds(colony, party, netted);
        self.keep();
        haul
    }

    /// Remembers a foray to the hedgerow: who went, and what was picked ripe and brought home in
    /// the basket, which goes into the journal and the satchel like anything from the Woods. Says
    /// which finds were new.
    pub fn back_from_foraging(&mut self, party: &[u64], basket: &[&str]) -> Vec<&'static str> {
        let colony = self.colony_mut();
        colony.forays += 1;
        for id in party {
            *colony.forays_by.entry(id.to_string()).or_default() += 1;
        }
        let new = keep_finds(colony, party, basket);
        colony.forage_drought = if new.is_empty() {
            colony.forage_drought + 1
        } else {
            0
        };
        self.keep();
        new
    }

    /// Remembers an expedition: who went, the way it went, and what came home. Each find goes
    /// into the journal and the satchel as first found by whoever found it, and the fish and bugs
    /// caught on the way into the journal, as they were let go. Any torn maps are kept to follow
    /// another day, as a scavenge's are. The furthest yet is kept with who got there, and the far
    /// places the map is to show. Each activity's own outings and dry spells are its own, and are
    /// left as they are. Says which finds were new.
    pub fn back_from_the_expedition(&mut self, home: &Homecoming) -> Vec<&'static str> {
        let id = self.colony.clone();
        let colony = self.colony_mut();
        colony.expeditions += 1;
        let party: Vec<String> = home.party.iter().map(u64::to_string).collect();
        for id in &party {
            *colony.expeditions_by.entry(id.clone()).or_default() += 1;
        }
        let (place, depth) = home.furthest;
        if colony.furthest.as_ref().is_none_or(|was| depth > was.depth) {
            colony.furthest = Some(Furthest {
                place: place.to_owned(),
                depth,
                party: party.clone(),
            });
        }
        colony
            .far_places
            .extend(home.far.iter().map(|place| (*place).to_owned()));
        let new = keep_found(colony, home.found);
        if !home.far.is_empty() {
            let new_from_afar = new.iter().any(|id| crate::finds::is_from_afar(id));
            colony.far_drought = if new_from_afar {
                0
            } else {
                colony.far_drought + 1
            };
        }
        let caught = keep_caught(colony, home.fish, home.bugs);
        for by in home.maps {
            keep_map(colony, &id, *by);
        }
        colony.expedition_pages.push(ExpeditionPage {
            route: home.route.iter().map(|place| (*place).to_owned()).collect(),
            stops: home.stops.iter().map(|place| (*place).to_owned()).collect(),
            party,
            found: home
                .found
                .iter()
                .filter(|(id, _)| crate::finds::find(id).is_some())
                .map(|(id, by)| ((*id).to_owned(), by.to_string()))
                .collect(),
            caught,
            standings: home.standings.to_vec(),
        });
        let over = colony.expedition_pages.len().saturating_sub(PAGES_KEPT);
        colony.expedition_pages.drain(..over);
        self.keep();
        new
    }

    /// Remembers an adventure played: that it was set off on, and finished if it was, by its
    /// package and its own id; and whatever came home, kept as an expedition's is. An adventure
    /// is played on a map of its own, so the furthest yet, the far places and the expeditions'
    /// pages are left as they are. Says which finds were new.
    pub fn back_from_an_adventure(&mut self, home: &AdventureHome) -> Vec<&'static str> {
        let id = self.colony.clone();
        let colony = self.colony_mut();
        let record = colony
            .adventures
            .entry(home.adventure.to_owned())
            .or_default();
        record.played += 1;
        if home.finished {
            record.finished += 1;
        }
        let new = keep_found(colony, home.found);
        keep_caught(colony, home.fish, home.bugs);
        for by in home.maps {
            keep_map(colony, &id, *by);
        }
        self.keep();
        new
    }

    /// Remembers a scavenge along the old track: who went, what came home in the basket, which
    /// goes into the journal and the satchel like anything from the Woods, and any torn maps
    /// found, by who found each, kept to follow another day. Says which finds were new.
    pub fn back_from_scavenging(
        &mut self,
        party: &[u64],
        basket: &[&str],
        maps: &[u64],
    ) -> Vec<&'static str> {
        let id = self.colony.clone();
        let colony = self.colony_mut();
        colony.scavenges += 1;
        for member in party {
            *colony.scavenges_by.entry(member.to_string()).or_default() += 1;
        }
        let new = keep_finds(colony, party, basket);
        colony.scavenge_drought = if new.is_empty() {
            colony.scavenge_drought + 1
        } else {
            0
        };
        for by in maps {
            keep_map(colony, &id, *by);
        }
        self.keep();
        new
    }

    /// Keeps a torn map that turned up somewhere else in the Woods, found by `by`, to follow
    /// another day. Says whether there was room for it among the maps held.
    pub fn found_a_map(&mut self, by: u64) -> bool {
        let id = self.colony.clone();
        let kept = keep_map(self.colony_mut(), &id, by);
        self.keep();
        kept
    }

    /// Remembers a treasure hunt: whatever the basket and the chest brought home goes into the
    /// journal and the satchel, and any maps found in the heaps along the way are kept. If the
    /// chest was dug up the map has been followed, and is put away; if not, it is kept for
    /// another day, the way just the same. Says which finds were new.
    pub fn back_from_a_treasure_hunt(
        &mut self,
        party: &[u64],
        map: u64,
        basket: &[&str],
        chest: &[&str],
        maps: &[u64],
    ) -> Vec<&'static str> {
        let id = self.colony.clone();
        let colony = self.colony_mut();
        colony.treasure_hunts += 1;
        let mut new = keep_finds(colony, party, basket);
        if !chest.is_empty() {
            colony.maps.retain(|kept| kept.seed != map);
            colony.chests += 1;
            let from_the_chest = keep_finds(colony, party, chest);
            colony.chest_drought = if from_the_chest.is_empty() {
                colony.chest_drought + 1
            } else {
                0
            };
            new.extend(from_the_chest);
        }
        for by in maps {
            keep_map(colony, &id, *by);
        }
        self.keep();
        new
    }

    /// Remembers the Cursor Sovereign seen off by `party`. The first time, its arrow comes home for
    /// the Hilltop; after that it is only a story worth telling again. Says whether it was the
    /// first time.
    pub fn bested_the_sovereign(&mut self, party: &[u64]) -> bool {
        let colony = self.colony_mut();
        colony.sovereign_bested += 1;
        let first = colony.sovereign_bested == 1;
        if first {
            keep_finds(colony, party, &["sovereign_arrow"]);
        }
        self.keep();
        first
    }

    /// Stands a find from the satchel on a Hilltop spot, planted if it is one that grows. Whatever
    /// stood there goes back into the satchel. Says whether it was placed.
    pub fn place(&mut self, spot: u8, id: &str) -> bool {
        if usize::from(spot) >= crate::hilltop::SPOTS.len() {
            return false;
        }
        let colony = self.colony_mut();
        if !take_from_satchel(colony, id, 1) {
            return false;
        }
        if let Some(old) = colony.hilltop.insert(spot, Standing::from_satchel(id)) {
            put_back(colony, old);
        }
        self.keep();
        true
    }

    /// Plants something lifted into the satchel again, on a Hilltop spot, as far as it had grown.
    /// Whatever stood there goes back into the satchel. Says whether it was planted.
    pub fn replant(&mut self, spot: u8, lifted: &Standing) -> bool {
        if usize::from(spot) >= crate::hilltop::SPOTS.len() {
            return false;
        }
        let colony = self.colony_mut();
        let Some(index) = colony.lifted.iter().position(|kept| kept == lifted) else {
            return false;
        };
        let standing = colony.lifted.remove(index);
        if let Some(old) = colony.hilltop.insert(spot, standing) {
            put_back(colony, old);
        }
        self.keep();
        true
    }

    /// Builds a plan on a Hilltop spot from finds in the satchel, taking exactly what it needs.
    /// Whatever stood there goes back into the satchel. Says whether it was built.
    pub fn build(&mut self, spot: u8, plan: &str) -> bool {
        let Some(plan) = crate::finds::plans::plan(plan) else {
            return false;
        };
        if usize::from(spot) >= crate::hilltop::SPOTS.len() {
            return false;
        }
        let colony = self.colony_mut();
        if !plan.ready(&colony.satchel) {
            return false;
        }
        for &(id, count) in plan.needs {
            take_from_satchel(colony, id, count);
        }
        if let Some(old) = colony.hilltop.insert(spot, Standing::built(plan.id)) {
            put_back(colony, old);
        }
        self.keep();
        true
    }

    /// Takes apart something built on a spot, every find it took going back into the satchel.
    /// Says what it was, if there was something built there.
    pub fn take_apart(&mut self, spot: u8) -> Option<Standing> {
        let colony = self.colony_mut();
        let standing = colony.hilltop.get(&spot)?;
        standing.comes_apart()?;
        let standing = colony.hilltop.remove(&spot)?;
        put_back(colony, standing.clone());
        self.keep();
        Some(standing)
    }

    /// Takes whatever stands on a spot back into the satchel: a find among the finds, anything
    /// growing lifted whole, anything built taken apart into its finds.
    pub fn pick_up(&mut self, spot: u8) -> Option<Standing> {
        let colony = self.colony_mut();
        let standing = colony.hilltop.remove(&spot)?;
        put_back(colony, standing.clone());
        self.keep();
        Some(standing)
    }

    /// Moves what stands on one spot to another, swapping with whatever is there.
    pub fn move_piece(&mut self, from: u8, to: u8) {
        if usize::from(to) >= crate::hilltop::SPOTS.len() || from == to {
            return;
        }
        let colony = self.colony_mut();
        let Some(moving) = colony.hilltop.remove(&from) else {
            return;
        };
        if let Some(there) = colony.hilltop.insert(to, moving) {
            colony.hilltop.insert(from, there);
        }
        self.keep();
    }

    /// Writes the book to disk beside itself and renames it into place. A failure is reported
    /// and otherwise ignored: the visit goes on, it is only not remembered.
    ///
    /// The book is laid out here, but written and flushed to disk on a thread of its own, so a
    /// piece moved on the Hilltop never waits on the disk; `settle` waits for it.
    fn keep(&mut self) {
        let Some(path) = &self.path else {
            return;
        };
        match fit(&mut self.book, &self.colony) {
            Some(bytes) => scribe::write(path.clone(), bytes),
            None => eprintln!(
                "formiga-hill: could not keep the colony's memories: they are too big to read \
                 back, so the visit is not remembered"
            ),
        }
    }
}

impl Drop for Memories {
    /// Whatever this book asked to be written is on disk before it is let go of.
    fn drop(&mut self) {
        if self.path.is_some() {
            settle();
        }
    }
}

/// Waits until every book asked to be written has been: before reading one back, and before Hill
/// closes, so nothing kept is lost.
pub fn settle() {
    scribe::settle();
}

/// The one thread that writes memories to disk, with the latest book for each file waiting its
/// turn: a book asked to be written again before the last was is written once, as it is now.
mod scribe {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};

    #[derive(Default)]
    struct Queue {
        waiting: BTreeMap<PathBuf, Vec<u8>>,
        /// Whether a book is being written this moment.
        writing: bool,
        /// Whether there is no thread to write on, so each book is written as it is kept.
        alone: bool,
    }

    #[derive(Default)]
    struct Scribe {
        queue: Mutex<Queue>,
        changed: Condvar,
    }

    fn scribe() -> &'static Scribe {
        static SCRIBE: OnceLock<&'static Scribe> = OnceLock::new();
        SCRIBE.get_or_init(|| {
            let scribe: &'static Scribe = Box::leak(Box::default());
            let started = std::thread::Builder::new()
                .name("formiga-hill memories".into())
                .spawn(|| scribe.work());
            if let Err(error) = started {
                eprintln!("formiga-hill: memories will be written as they are kept: {error}");
                scribe.queue().alone = true;
            }
            scribe
        })
    }

    impl Scribe {
        fn queue(&self) -> MutexGuard<'_, Queue> {
            self.queue
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        fn wait<'a>(&self, queue: MutexGuard<'a, Queue>) -> MutexGuard<'a, Queue> {
            self.changed
                .wait(queue)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        /// Writes each book as it comes, for as long as Hill runs.
        fn work(&self) {
            loop {
                let (path, bytes) = {
                    let mut queue = self.queue();
                    loop {
                        if let Some(next) = queue.waiting.pop_first() {
                            queue.writing = true;
                            break next;
                        }
                        queue = self.wait(queue);
                    }
                };
                put_down(&path, &bytes);
                self.queue().writing = false;
                self.changed.notify_all();
            }
        }
    }

    /// Writes one book, saying so if it couldn't be: the visit goes on, only not remembered.
    fn put_down(path: &Path, bytes: &[u8]) {
        if let Err(error) = crate::sharing::write_atomically(path, bytes) {
            eprintln!("formiga-hill: could not keep the colony's memories: {error}");
        }
    }

    /// Has `bytes` written at `path` soon, in place of anything still waiting to be written there.
    pub fn write(path: PathBuf, bytes: Vec<u8>) {
        let scribe = scribe();
        let mut queue = scribe.queue();
        if queue.alone {
            drop(queue);
            put_down(&path, &bytes);
            return;
        }
        queue.waiting.insert(path, bytes);
        drop(queue);
        scribe.changed.notify_all();
    }

    /// Waits until nothing is waiting to be written, or being written.
    pub fn settle() {
        let scribe = scribe();
        let mut queue = scribe.queue();
        while queue.writing || !queue.waiting.is_empty() {
            queue = scribe.wait(queue);
        }
    }
}

/// Takes `count` of a find out of the satchel, if there are that many there. Says whether it did.
fn take_from_satchel(colony: &mut ColonyMemories, id: &str, count: u32) -> bool {
    let Some(there) = colony.satchel.get_mut(id).filter(|there| **there >= count) else {
        return false;
    };
    *there -= count;
    if *there == 0 {
        colony.satchel.remove(id);
    }
    true
}

/// Puts something taken off the Hilltop back into the satchel: a find that never grows among the
/// finds, anything planted lifted whole, so nothing is ever less grown for having been moved, and
/// anything built taken apart, every find it took given back.
fn put_back(colony: &mut ColonyMemories, standing: Standing) {
    if let Some(finds) = standing.comes_apart() {
        for &(id, count) in finds {
            *colony.satchel.entry(id.to_owned()).or_default() += count;
        }
    } else if standing.back_among_finds() {
        *colony.satchel.entry(standing.id().to_owned()).or_default() += 1;
    } else {
        colony.lifted.push(standing);
    }
}

/// Keeps a torn map found by `by`, if there is room among the maps held: each map its own, from
/// the colony and how many have turned up before it. Says whether it was kept.
fn keep_map(colony: &mut ColonyMemories, id: &str, by: u64) -> bool {
    if colony.maps.len() >= crate::track::scavenging::MAPS_HELD {
        return false;
    }
    colony.maps_found += 1;
    let seed = id.bytes().fold(
        0xcbf2_9ce4_8422_2325 ^ u64::from(colony.maps_found).rotate_left(32),
        |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3),
    );
    colony.maps.push(TreasureMap {
        seed,
        found_by: by.to_string(),
    });
    true
}

/// Keeps a souvenir in the display case, once.
fn keep_souvenir(colony: &mut ColonyMemories, souvenir: &str) {
    if !colony.souvenirs.iter().any(|kept| kept == souvenir) {
        colony.souvenirs.push(souvenir.to_owned());
    }
}

/// Puts finds into the journal and the satchel. Says which were new.
fn keep_finds(colony: &mut ColonyMemories, party: &[u64], finds: &[&str]) -> Vec<&'static str> {
    let leader = party.first().map(u64::to_string).unwrap_or_default();
    let mut new = Vec::new();
    for id in finds {
        let Some(find) = crate::finds::find(id) else {
            continue;
        };
        let record = colony.finds.entry(find.id.to_owned()).or_default();
        if record.count == 0 {
            record.first_by.clone_from(&leader);
            new.push(find.id);
        }
        record.count += 1;
        *colony.satchel.entry(find.id.to_owned()).or_default() += 1;
    }
    new
}

/// Puts finds into the journal and the satchel, each as found by whoever is given for it. Says
/// which were new.
fn keep_found(colony: &mut ColonyMemories, found: &[(&str, u64)]) -> Vec<&'static str> {
    let mut new = Vec::new();
    for &(id, by) in found {
        let Some(find) = crate::finds::find(id) else {
            continue;
        };
        let record = colony.finds.entry(find.id.to_owned()).or_default();
        if record.count == 0 {
            record.first_by = by.to_string();
            new.push(find.id);
        }
        record.count += 1;
        *colony.satchel.entry(find.id.to_owned()).or_default() += 1;
    }
    new
}

/// Reads the book at `path`. A newer Hill's book is told by its version alone, whatever else is
/// in it, so it is never mistaken for an unreadable one and set aside.
fn find(path: &Path) -> Found {
    #[derive(Deserialize)]
    struct Versioned {
        version: u32,
    }
    // A book still on its way to disk is read as it will be.
    settle();
    let Ok(metadata) = fs::metadata(path) else {
        return Found::Missing;
    };
    let Some(bytes) = (metadata.len() <= MAX_BYTES)
        .then(|| fs::read(path).ok())
        .flatten()
    else {
        return Found::Unreadable;
    };
    if serde_json::from_slice::<Versioned>(&bytes).is_ok_and(|book| book.version > VERSION) {
        return Found::Newer;
    }
    serde_json::from_slice::<Book>(&bytes).map_or(Found::Unreadable, Found::Good)
}

/// Where to set an unreadable book aside: beside it, under a name nothing has yet. A book set
/// aside before is never overwritten by the next, which matters when the first was the one
/// worth keeping: a book from a newer Hill, set aside by an older one that then started afresh,
/// is still there after the fresh book is set aside in its turn.
pub fn set_aside(path: &Path) -> PathBuf {
    let named = |number: u32| {
        let mut aside = path.as_os_str().to_owned();
        aside.push(".unreadable");
        if number > 1 {
            aside.push(format!("-{number}"));
        }
        PathBuf::from(aside)
    };
    let mut number = 1;
    while fs::symlink_metadata(named(number)).is_ok() {
        number += 1;
    }
    named(number)
}

/// Writes `book` at `path`, whole and small enough for Hill to read back (see `fit`). Should the
/// colony visiting be too big on its own, nothing is written, so the last book kept stays as it
/// is and can still be read.
fn write(path: &Path, book: &mut Book, colony: &str) -> std::io::Result<()> {
    let bytes = fit(book, colony).ok_or_else(|| {
        std::io::Error::other(
            "this colony's memories are too big to read back, so the visit is not remembered",
        )
    })?;
    crate::sharing::write_atomically(path, &bytes)
}

/// The book as it is to be written, small enough for Hill to read back: laid out to read if
/// that fits, packed tight if not. Should even that be too big, the other colonies seen least
/// lately are let go of, one at a time, each said so; `colony`, the one visiting, never is.
/// `None` if `colony` on its own is too big.
fn fit(book: &mut Book, colony: &str) -> Option<Vec<u8>> {
    let encode = |book: &Book, pretty: bool| {
        let written = Written {
            version: VERSION,
            colonies: &book.colonies,
        };
        let bytes = if pretty {
            serde_json::to_vec_pretty(&written)
        } else {
            serde_json::to_vec(&written)
        };
        bytes.ok().filter(|bytes| bytes.len() as u64 <= MAX_BYTES)
    };
    if let Some(bytes) = encode(book, true) {
        return Some(bytes);
    }
    loop {
        if let Some(bytes) = encode(book, false) {
            return Some(bytes);
        }
        let (least_lately, _) = book
            .colonies
            .iter()
            .filter(|(id, _)| id.as_str() != colony)
            .min_by_key(|(id, other)| (other.last_arrived, other.visits, id.as_str()))?;
        let least_lately = least_lately.clone();
        book.colonies.remove(&least_lately);
        eprintln!(
            "formiga-hill: the memories grew too big to read back, so the colony seen least \
             lately ({least_lately}) is no longer remembered"
        );
    }
}

/// Fish and bugs caught on the way, into the journal as they were let go; says which kinds.
fn keep_caught(
    colony: &mut ColonyMemories,
    fish: &[(&str, f32, u64)],
    bugs: &[(&str, f32, u64)],
) -> Vec<String> {
    let mut caught = Vec::new();
    for &(id, length, by) in fish {
        let Some(fish) = crate::fishing::fish::fish(id) else {
            continue;
        };
        let record = colony.fish.entry(fish.id.to_owned()).or_default();
        if record.count == 0 {
            record.first_by = by.to_string();
        }
        record.count += 1;
        record.longest = record.longest.max(length);
        caught.push(fish.id.to_owned());
    }
    for &(id, size, by) in bugs {
        let Some(bug) = crate::meadow::bugs::bug(id) else {
            continue;
        };
        let record = colony.bugs.entry(bug.id.to_owned()).or_default();
        if record.count == 0 {
            record.first_by = by.to_string();
        }
        record.count += 1;
        record.biggest = record.biggest.max(size);
        caught.push(bug.id.to_owned());
    }
    caught
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hill-memories-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// Clears a scratch folder after a test. A book opened last may still be alive, and opening
    /// one can ask the scribe to write it (going back to the last good copy, say), so the folder
    /// is cleared only once every write asked for has landed: otherwise a book renamed into
    /// place while the folder is being emptied leaves it not empty, and clearing it fails.
    fn tidy(dir: &Path) {
        settle();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn memories_survive_a_new_visit_and_stay_with_their_colony() {
        let dir = scratch("survive");
        let mut first = Memories::open(Some(&dir), "aaaaaaaaaaaaaaaa");
        first.arrived();
        first.finished("pkg/picnic".into(), &["picnic_ribbon".into()]);

        let again = Memories::open(Some(&dir), "aaaaaaaaaaaaaaaa");
        assert_eq!(again.colony().visits, 1);
        assert!(again.colony().stories.contains("pkg/picnic"));
        assert_eq!(again.colony().souvenirs, vec!["picnic_ribbon".to_owned()]);

        let other = Memories::open(Some(&dir), "bbbbbbbbbbbbbbbb");
        assert_eq!(other.colony(), &ColonyMemories::default());
        tidy(&dir);
    }

    #[test]
    fn a_souvenir_is_kept_once() {
        let mut memories = Memories::open(None, "c");
        memories.finished("p/s".into(), &["oak_acorn".into()]);
        memories.finished("p/s".into(), &["oak_acorn".into()]);
        assert_eq!(memories.colony().souvenirs.len(), 1);
    }

    #[test]
    fn hide_and_seek_remembers_each_seekers_quickest_and_gives_one_ticket() {
        let mut memories = Memories::open(None, "c");
        assert!(memories.found_everyone(7, 40.0));
        assert!(!memories.found_everyone(7, 55.0));
        assert!(
            memories.found_everyone(9, 61.0),
            "each seeker has its own best"
        );
        assert!(memories.found_everyone(7, 21.5));
        assert_eq!(memories.colony().quickest_seekers["7"], 21.5);
        assert_eq!(memories.colony().quickest_seekers["9"], 61.0);
        assert_eq!(memories.colony().souvenirs, vec!["fair_ticket".to_owned()]);
    }

    #[test]
    fn the_sack_race_remembers_each_racers_quickest_and_gives_one_rosette() {
        let mut memories = Memories::open(None, "c");
        assert!(
            memories.raced(&[(7, 14.0), (9, 18.5)]).is_empty(),
            "a first race is nobody's quickest yet: there was nothing to beat"
        );
        assert_eq!(memories.raced(&[(9, 16.0), (7, 15.0)]), vec![9]);
        assert_eq!(memories.colony().quickest_racers["7"], 14.0);
        assert_eq!(memories.colony().quickest_racers["9"], 16.0);
        memories.raced(&[(11, 30.0)]);
        assert_eq!(memories.colony().quickest_racers["11"], 30.0);
        assert_eq!(memories.colony().souvenirs, vec!["race_rosette".to_owned()]);
    }

    #[test]
    fn the_high_striker_remembers_each_best_swing_and_gives_one_bell() {
        let mut memories = Memories::open(None, "c");
        assert!(memories.struck(&[(7, 0.6), (9, 1.0)]).is_empty());
        assert_eq!(memories.struck(&[(7, 0.8), (9, 0.4)]), vec![7]);
        assert_eq!(memories.colony().highest_strikes["7"], 0.8);
        assert_eq!(memories.colony().highest_strikes["9"], 1.0);
        memories.found_everyone(7, 30.0);
        memories.struck(&[(7, 0.2)]);
        assert_eq!(
            memories.colony().souvenirs,
            vec!["striker_bell".to_owned(), "fair_ticket".to_owned()]
        );
    }

    #[test]
    fn hoopla_remembers_each_players_most_rings_in_a_turn_and_gives_one_teddy() {
        let mut memories = Memories::open(None, "c");
        assert!(
            memories.hooped(&[(7, 1), (9, 0)]).is_empty(),
            "a first game is nobody's best yet: there was nothing to beat"
        );
        assert_eq!(memories.hooped(&[(7, 1), (9, 2)]), vec![9]);
        assert_eq!(memories.hooped(&[(7, 3)]), vec![7]);
        assert_eq!(memories.colony().most_rings["7"], 3);
        assert_eq!(memories.colony().most_rings["9"], 2);
        assert_eq!(memories.colony().souvenirs, vec!["hoopla_teddy".to_owned()]);
    }

    #[test]
    fn the_tug_of_war_counts_each_winners_wins_and_gives_one_knot_of_rope() {
        let mut memories = Memories::open(None, "c");
        memories.tugged(&[7, 9]);
        memories.tugged(&[7, 11]);
        assert_eq!(memories.colony().tug_wins["7"], 2);
        assert_eq!(memories.colony().tug_wins["9"], 1);
        assert_eq!(memories.colony().tug_wins["11"], 1);
        assert_eq!(memories.colony().souvenirs, vec!["tug_rope".to_owned()]);
    }

    #[test]
    fn a_book_kept_before_hoopla_and_the_tug_of_war_reads_with_neither_record() {
        let book: Book = serde_json::from_str(
            r#"{"version": 2, "colonies": {"c": {"visits": 3, "quickest_racers": {"7": 12.5}}}}"#,
        )
        .unwrap();
        let colony = &book.colonies["c"];
        assert!(colony.most_rings.is_empty() && colony.tug_wins.is_empty());
        assert_eq!(colony.quickest_racers["7"], 12.5);
    }

    #[test]
    fn finds_come_home_into_the_journal_and_the_satchel() {
        let mut memories = Memories::open(None, "c");
        let new =
            memories.back_from_the_woods(&[7, 9], &["pinecone", "pinecone", "geode", "nonsense"]);
        assert_eq!(new, vec!["pinecone", "geode"]);
        let colony = memories.colony();
        assert_eq!(colony.finds["pinecone"].count, 2);
        assert_eq!(colony.finds["geode"].first_by, "7");
        assert_eq!(colony.satchel["pinecone"], 2);
        assert_eq!(colony.outings_by["9"], 1);
        assert_eq!(colony.drought, 0);
        memories.back_from_the_woods(&[9], &["pinecone"]);
        assert_eq!(memories.colony().drought, 1, "nothing new that time");
        assert_eq!(memories.colony().finds["pinecone"].first_by, "7");
    }

    #[test]
    fn fish_are_remembered_and_let_go_and_snags_come_home() {
        let mut memories = Memories::open(None, "c");
        let haul = memories.back_from_fishing(
            &[7, 9],
            &[("perch", 21.0), ("perch", 25.5), ("carp", 40.0)],
            &["geode"],
        );
        assert_eq!(haul.new_kinds, vec!["perch", "carp"]);
        assert_eq!(
            haul.longest_yet,
            vec!["perch"],
            "the second perch beat the first"
        );
        assert_eq!(haul.new_finds, vec!["geode"]);
        let colony = memories.colony();
        assert_eq!(colony.fish["perch"].count, 2);
        assert_eq!(colony.fish["perch"].longest, 25.5);
        assert_eq!(colony.fish["carp"].first_by, "7");
        assert_eq!(
            colony.satchel["geode"], 1,
            "a snag comes home for the Hilltop"
        );
        assert_eq!(colony.fish_drought, 0);
        assert_eq!(colony.outings, 0, "fishing is not a rummage");
        let haul = memories.back_from_fishing(&[9], &[("perch", 20.0)], &[]);
        assert!(haul.new_kinds.is_empty() && haul.longest_yet.is_empty());
        assert_eq!(memories.colony().fish_drought, 1);
        assert_eq!(memories.colony().fishing_trips, 2);
    }

    #[test]
    fn bugs_are_remembered_and_let_go_and_whatever_else_was_netted_comes_home() {
        let mut memories = Memories::open(None, "c");
        let haul = memories.back_from_the_meadow(
            &[7, 9],
            &[("ladybird", 6.0), ("ladybird", 7.5), ("moon_moth", 110.0)],
            &["jay_feather"],
        );
        assert_eq!(haul.new_kinds, vec!["ladybird", "moon_moth"]);
        assert_eq!(haul.longest_yet, vec!["ladybird"]);
        assert_eq!(haul.new_finds, vec!["jay_feather"]);
        let colony = memories.colony();
        assert_eq!(colony.bugs["ladybird"].count, 2);
        assert_eq!(colony.bugs["ladybird"].biggest, 7.5);
        assert_eq!(colony.bugs["moon_moth"].first_by, "7");
        assert_eq!(colony.satchel["jay_feather"], 1);
        assert_eq!(colony.bug_drought, 0);
        let haul = memories.back_from_the_meadow(&[9], &[("ladybird", 5.0)], &[]);
        assert!(haul.new_kinds.is_empty() && haul.longest_yet.is_empty());
        assert_eq!(memories.colony().bug_drought, 1);
        assert_eq!(memories.colony().bug_hunts, 2);
    }

    #[test]
    fn forays_keep_their_own_count_and_bring_their_basket_home() {
        let mut memories = Memories::open(None, "c");
        let new = memories.back_from_foraging(
            &[9, 7],
            &["blackberries", "blackberries", "hazelnut", "nonsense"],
        );
        assert_eq!(new, vec!["blackberries", "hazelnut"]);
        let colony = memories.colony();
        assert_eq!(colony.forays, 1);
        assert_eq!(colony.forays_by["7"], 1);
        assert_eq!(
            colony.finds["hazelnut"].first_by, "9",
            "whoever led found it"
        );
        assert_eq!(colony.finds["blackberries"].count, 2);
        assert_eq!(colony.satchel["blackberries"], 2, "picked, for the Hilltop");
        assert_eq!(colony.forage_drought, 0);
        assert_eq!(colony.outings, 0, "a foray is not a rummage");
        assert_eq!(colony.drought, 0);
        memories.back_from_foraging(&[7], &["hazelnut"]);
        assert_eq!(memories.colony().forage_drought, 1, "nothing new that time");
        assert_eq!(memories.colony().forays_by["7"], 2);
        assert_eq!(memories.colony().finds["hazelnut"].first_by, "9");
        memories.back_from_foraging(&[7], &[]);
        assert_eq!(memories.colony().forage_drought, 2);
        assert_eq!(memories.colony().forays, 3);
    }

    #[test]
    fn scavenges_keep_their_own_count_and_their_maps_until_followed() {
        let mut memories = Memories::open(None, "c");
        let new = memories.back_from_scavenging(
            &[9, 7],
            &["tin_soldier", "tin_soldier", "brass_bell", "nonsense"],
            &[7],
        );
        assert_eq!(new, vec!["tin_soldier", "brass_bell"]);
        let colony = memories.colony();
        assert_eq!(colony.scavenges, 1);
        assert_eq!(colony.scavenges_by["7"], 1);
        assert_eq!(
            colony.finds["brass_bell"].first_by, "9",
            "whoever led found it"
        );
        assert_eq!(colony.satchel["tin_soldier"], 2);
        assert_eq!(colony.maps.len(), 1);
        assert_eq!(colony.maps[0].found_by, "7", "the map is the finder's");
        assert_eq!(colony.outings, 0, "a scavenge is not a rummage");
        assert_eq!(colony.forays, 0);
        memories.back_from_scavenging(&[7], &["tin_soldier"], &[]);
        assert_eq!(
            memories.colony().scavenge_drought,
            1,
            "nothing new that time"
        );
        // Another map, from a rummage, is a different map.
        assert!(memories.found_a_map(9));
        let maps = memories.colony().maps.clone();
        assert_eq!(maps.len(), 2);
        assert_ne!(maps[0].seed, maps[1].seed);
        // Following one to its chest puts it away, and the chest's things come home.
        let first = maps[0].seed;
        let new = memories.back_from_a_treasure_hunt(
            &[9],
            first,
            &["straw_hat"],
            &["golden_axe", "copper_kettle"],
            &[],
        );
        assert_eq!(new, vec!["straw_hat", "golden_axe", "copper_kettle"]);
        let colony = memories.colony();
        assert_eq!(colony.maps, vec![maps[1].clone()]);
        assert_eq!((colony.treasure_hunts, colony.chests), (1, 1));
        assert_eq!(colony.chest_drought, 0);
        assert_eq!(colony.finds["golden_axe"].first_by, "9");
    }

    #[test]
    fn a_treasure_hunt_that_runs_out_of_light_keeps_its_map_and_there_are_only_so_many() {
        let mut memories = Memories::open(None, "c");
        assert!(memories.found_a_map(7));
        let map = memories.colony().maps[0].seed;
        let new = memories.back_from_a_treasure_hunt(&[7], map, &["tin_soldier"], &[], &[9]);
        assert_eq!(
            new,
            vec!["tin_soldier"],
            "what the heaps gave still comes home"
        );
        let colony = memories.colony();
        assert_eq!(colony.maps.len(), 2, "kept, and the one found on the way");
        assert_eq!(colony.maps[0].seed, map, "the same map, the same way");
        assert_eq!((colony.treasure_hunts, colony.chests), (1, 0));
        for _ in 0..10 {
            memories.found_a_map(7);
        }
        assert_eq!(
            memories.colony().maps.len(),
            crate::track::scavenging::MAPS_HELD
        );
        // A book written before there were any maps reads with none.
        let old: ColonyMemories = serde_json::from_str(r#"{"visits": 3}"#).unwrap();
        assert!(old.maps.is_empty() && old.scavenges == 0);
    }

    #[test]
    fn the_sovereign_leaves_its_arrow_only_once() {
        let mut memories = Memories::open(None, "c");
        assert!(memories.bested_the_sovereign(&[7, 9]));
        assert_eq!(memories.colony().satchel["sovereign_arrow"], 1);
        assert_eq!(memories.colony().finds["sovereign_arrow"].first_by, "7");
        assert!(!memories.bested_the_sovereign(&[9]));
        assert_eq!(
            memories.colony().satchel["sovereign_arrow"],
            1,
            "one arrow, ever"
        );
        assert_eq!(memories.colony().sovereign_bested, 2);
    }

    #[test]
    fn the_hilltop_takes_from_the_satchel_and_gives_back() {
        let mut memories = Memories::open(None, "c");
        memories.back_from_the_woods(&[7], &["pinecone", "geode"]);
        assert!(!memories.place(3, "brass_lens"), "not in the satchel");
        assert!(memories.place(3, "pinecone"));
        assert!(!memories.colony().satchel.contains_key("pinecone"));
        assert!(memories.place(3, "geode"), "a spot takes anything");
        assert_eq!(memories.colony().hilltop[&3], Standing::from("geode"));
        assert_eq!(
            memories.colony().satchel["pinecone"],
            1,
            "what stood there went back"
        );
        memories.move_piece(3, 10);
        assert_eq!(
            memories.colony().hilltop.get(&10),
            Some(&Standing::from("geode"))
        );
        assert_eq!(memories.pick_up(10), Some(Standing::from("geode")));
        assert!(memories.colony().hilltop.is_empty());
        assert_eq!(memories.colony().satchel["geode"], 1);
        assert!(memories.colony().lifted.is_empty());
        assert!(!memories.place(99, "geode"), "no such spot");
    }

    #[test]
    fn something_planted_grows_a_stage_with_each_visit_and_never_shrinks() {
        let mut memories = Memories::open(None, "c");
        memories.back_from_the_woods(&[7], &["bluebell_bulb", "pinecone"]);
        assert!(memories.place(4, "bluebell_bulb"));
        assert!(memories.place(5, "pinecone"));
        assert_eq!(memories.colony().hilltop[&4].stage(), Some(0));
        let stages = crate::finds::growing::growth("bluebell_bulb")
            .unwrap()
            .stages
            .len();
        let mut was = 0;
        for visit in 1..=stages {
            let grown = memories.arrived();
            assert_eq!(grown.len(), 1, "only the bulb grows, visit {visit}");
            assert_eq!(grown[0].0, 4);
            // Fully grown counts as further on than any stage.
            let now = memories.colony().hilltop[&4].stage().unwrap_or(u8::MAX);
            assert!(now > was, "it went from {was} to {now}");
            was = now;
        }
        assert_eq!(
            memories.colony().hilltop[&4],
            Standing::from("bluebell_bulb"),
            "after its last stage, a full clump of bluebells"
        );
        for _ in 0..5 {
            assert!(memories.arrived().is_empty(), "grown is grown");
        }
        assert_eq!(
            memories.colony().hilltop[&4],
            Standing::from("bluebell_bulb")
        );
        assert_eq!(memories.colony().hilltop[&5], Standing::from("pinecone"));
    }

    #[test]
    fn growth_goes_with_what_was_planted_moved_or_lifted() {
        let mut memories = Memories::open(None, "c");
        memories.back_from_the_woods(&[7], &["acorn_stash", "acorn_stash"]);
        assert!(memories.place(2, "acorn_stash"));
        memories.arrived();
        memories.move_piece(2, 12);
        assert_eq!(memories.colony().hilltop[&12].stage(), Some(1), "moved");
        let lifted = memories.pick_up(12).unwrap();
        assert_eq!(lifted.stage(), Some(1));
        assert_eq!(
            memories.colony().satchel["acorn_stash"],
            1,
            "the seedling is lifted, not turned back into an acorn"
        );
        assert_eq!(memories.colony().lifted, vec![lifted.clone()]);
        memories.arrived();
        assert_eq!(
            memories.colony().lifted[0].stage(),
            Some(1),
            "nothing grows in the satchel, and nothing shrinks there"
        );
        assert!(memories.replant(7, &lifted));
        assert_eq!(memories.colony().hilltop[&7].stage(), Some(1));
        assert!(memories.colony().lifted.is_empty());
        assert!(!memories.replant(8, &lifted), "it was only lifted once");
        // Planting the other acorn on top lifts the seedling again, still as grown.
        assert!(memories.place(7, "acorn_stash"));
        assert_eq!(memories.colony().hilltop[&7].stage(), Some(0));
        assert_eq!(memories.colony().lifted, [lifted]);
    }

    #[test]
    fn building_takes_exactly_its_finds_and_taking_it_apart_gives_them_back() {
        let mut memories = Memories::open(None, "c");
        memories.back_from_the_woods(
            &[7],
            &["smooth_pebble", "smooth_pebble", "geode", "brass_lens"],
        );
        assert!(
            !memories.build(4, "grand_cairn"),
            "two pebbles are not enough"
        );
        assert!(!memories.build(4, "no_such_plan"));
        memories.back_from_the_woods(&[7], &["smooth_pebble", "smooth_pebble"]);
        let before = memories.colony().satchel.clone();
        assert!(memories.place(4, "geode"));
        assert!(memories.build(4, "grand_cairn"), "built over the geode");
        let colony = memories.colony();
        assert_eq!(colony.hilltop[&4], Standing::built("grand_cairn"));
        assert_eq!(colony.satchel["smooth_pebble"], 1, "three of four taken");
        assert_eq!(colony.satchel["geode"], 1, "what stood there went back");
        assert_eq!(colony.satchel["brass_lens"], 1, "nothing else touched");
        memories.move_piece(4, 9);
        assert_eq!(memories.take_apart(9), Some(Standing::built("grand_cairn")));
        assert!(memories.colony().hilltop.is_empty());
        assert_eq!(memories.colony().satchel, before, "every find given back");
        assert!(memories.colony().lifted.is_empty());
        assert_eq!(memories.take_apart(9), None, "nothing left to take apart");
        // Putting it back in the satchel takes it apart too, and a find is not taken apart.
        assert!(memories.build(1, "grand_cairn"));
        assert!(memories.place(2, "geode"));
        assert_eq!(memories.take_apart(2), None);
        memories.pick_up(1);
        assert_eq!(memories.colony().satchel["smooth_pebble"], 4);
    }

    #[test]
    fn an_old_book_reads_with_what_stood_on_its_hilltop_fully_grown() {
        let dir = scratch("old-book");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(FILE),
            r#"{
                "version": 1,
                "colonies": {
                    "c": {
                        "visits": 4,
                        "satchel": {"bluebell_bulb": 2},
                        "hilltop": {"3": "bluebell_bulb", "9": "acorn_stash", "12": "geode"},
                        "finds": {"geode": {"count": 1, "first_by": "7"}}
                    }
                }
            }"#,
        )
        .unwrap();
        let mut memories = Memories::open(Some(&dir), "c");
        let colony = memories.colony();
        assert_eq!(colony.visits, 4);
        assert_eq!(colony.hilltop.len(), 3);
        assert!(
            colony.hilltop.values().all(|standing| !standing.growing()),
            "nothing standing before anything grew is any less than it was"
        );
        assert_eq!(colony.hilltop[&3], Standing::from("bluebell_bulb"));
        assert_eq!(colony.satchel["bluebell_bulb"], 2);
        assert!(memories.arrived().is_empty(), "nothing to grow");
        let again = Memories::open(Some(&dir), "c");
        assert_eq!(again.colony().hilltop[&9], Standing::from("acorn_stash"));
        assert_eq!(again.colony().visits, 5);
        tidy(&dir);
    }

    #[test]
    fn an_expeditions_page_keeps_how_its_party_stood_and_says_it_from_the_side_that_felt_it() {
        use formiga_travel::Standing;
        let mut snapshot = formiga_travel::sample::snapshot();
        let ids: Vec<u64> = snapshot.travelers.iter().map(|t| t.id.0).collect();
        let (a, b, c) = (ids[0], ids[1], ids[2]);
        let pair =
            |one: u64, other: u64, standing, felt_by: Option<u64>| formiga_travel::TravelStanding {
                a: formiga_travel::TravelerId(one.min(other)),
                b: formiga_travel::TravelerId(one.max(other)),
                standing,
                felt_by: felt_by.map(formiga_travel::TravelerId),
            };
        snapshot.standings = vec![
            pair(a, b, Standing::ShyOf, Some(b.max(a))),
            pair(a, c, Standing::Polite, None),
            pair(b, c, Standing::Rivals, None),
        ];
        let cast = crate::cast::Cast::new(snapshot).unwrap();
        let kept = KeptStanding::among(&cast, &[a, b, c]);
        assert_eq!(kept.len(), 2, "politeness is not worth a line: {kept:?}");
        let mut memories = Memories::open(None, "c");
        memories.back_from_the_expedition(&Homecoming {
            party: &[a, b, c],
            standings: &kept,
            ..Default::default()
        });
        let bytes = serde_json::to_vec(memories.colony()).unwrap();
        let read: ColonyMemories = serde_json::from_slice(&bytes).unwrap();
        let page = &read.expedition_pages[0];
        assert_eq!(page.standings, kept);
        let who = |id: &str| {
            cast.member(id.parse().unwrap())
                .map_or("someone".to_owned(), |member| member.name.clone())
        };
        let shy = if b > a { b } else { a };
        let other = if shy == a { b } else { a };
        assert_eq!(
            page.standings[0].said(&who),
            Some(format!(
                "{} was shy of {}",
                who(&shy.to_string()),
                who(&other.to_string())
            ))
        );
        assert_eq!(
            page.standings[1].said(&who),
            Some(format!(
                "{} and {} were rivals",
                who(&b.min(c).to_string()),
                who(&b.max(c).to_string())
            ))
        );
        // A page from before kept no standings, and still reads.
        let old: ExpeditionPage = serde_json::from_str(
            r#"{"route": [], "stops": [], "party": ["7"], "found": [], "caught": []}"#,
        )
        .unwrap();
        assert!(old.standings.is_empty());
    }

    #[test]
    fn an_expedition_is_remembered_with_who_found_what_and_how_far_it_went() {
        let mut memories = Memories::open(None, "c");
        let home = Homecoming {
            party: &[7, 9, 11],
            route: &["edge", "glade", "signpost", "far_falls"],
            stops: &["glade", "far_falls"],
            furthest: ("far_falls", 4),
            far: &["far_falls"],
            found: &[("pinecone", 9), ("falls_pearl", 11), ("nonsense", 7)],
            fish: &[("perch", 21.0, 9)],
            bugs: &[("ladybird", 6.5, 7)],
            maps: &[],
            standings: &[],
        };
        let new = memories.back_from_the_expedition(&home);
        assert_eq!(new, vec!["pinecone", "falls_pearl"]);
        let colony = memories.colony();
        assert_eq!(colony.expeditions, 1);
        assert_eq!(colony.expeditions_by["11"], 1);
        assert_eq!(
            colony.finds["falls_pearl"].first_by, "11",
            "found first by whoever found it, not whoever led"
        );
        assert_eq!(colony.finds["pinecone"].first_by, "9");
        assert_eq!(colony.satchel["falls_pearl"], 1);
        assert_eq!(colony.fish["perch"].first_by, "9");
        assert_eq!(colony.bugs["ladybird"].biggest, 6.5);
        let furthest = colony.furthest.as_ref().unwrap();
        assert_eq!((furthest.place.as_str(), furthest.depth), ("far_falls", 4));
        assert_eq!(furthest.party, vec!["7", "9", "11"]);
        assert!(colony.far_places.contains("far_falls"));
        assert_eq!(colony.far_drought, 0, "something new came from afar");
        let page = &colony.expedition_pages[0];
        assert_eq!(page.route, vec!["edge", "glade", "signpost", "far_falls"]);
        assert_eq!(page.stops, vec!["glade", "far_falls"]);
        assert_eq!(page.found.len(), 2, "only what Hill knows goes on the page");
        assert_eq!(page.caught, vec!["perch", "ladybird"]);
        // Each activity's own counts and dry spells, the secret's among them, are its own.
        assert_eq!(colony.outings, 0);
        assert_eq!(colony.drought, 0);
        assert_eq!(colony.fishing_trips, 0);
        assert_eq!(colony.bug_hunts, 0);
        assert_eq!(colony.forays, 0);
        assert!(colony.outings_by.is_empty());
        // A shorter one is not the furthest, and nothing new from afar is a dry spell.
        let nearer = Homecoming {
            party: &[9],
            route: &["edge", "meadow", "log", "far_falls"],
            stops: &["far_falls"],
            furthest: ("far_falls", 4),
            far: &["far_falls"],
            found: &[("falls_pearl", 9)],
            ..Homecoming::default()
        };
        memories.back_from_the_expedition(&nearer);
        let colony = memories.colony();
        assert_eq!(colony.far_drought, 1);
        assert_eq!(
            colony.furthest.as_ref().unwrap().party,
            vec!["7", "9", "11"]
        );
        assert_eq!(colony.finds["falls_pearl"].first_by, "11");
        assert_eq!(colony.finds["falls_pearl"].count, 2);
        // Not going far leaves the dry spell as it was.
        let short = Homecoming {
            party: &[9],
            route: &["edge", "hedgerow"],
            furthest: ("hedgerow", 1),
            ..Homecoming::default()
        };
        for _ in 0..PAGES_KEPT + 3 {
            memories.back_from_the_expedition(&short);
        }
        let colony = memories.colony();
        assert_eq!(colony.far_drought, 1);
        assert_eq!(colony.expeditions as usize, PAGES_KEPT + 5);
        assert_eq!(
            colony.expedition_pages.len(),
            PAGES_KEPT,
            "the oldest pages give way"
        );
        assert_eq!(colony.expedition_pages[0].route, vec!["edge", "hedgerow"]);
    }

    #[test]
    fn a_torn_map_found_on_an_expedition_is_kept_as_a_scavenges_is() {
        let mut memories = Memories::open(None, "c");
        let home = Homecoming {
            party: &[7, 9],
            route: &["edge", "glade", "old_track"],
            stops: &["old_track"],
            furthest: ("old_track", 3),
            found: &[("tin_soldier", 9)],
            maps: &[9],
            ..Homecoming::default()
        };
        memories.back_from_the_expedition(&home);
        let colony = memories.colony();
        assert_eq!(colony.maps.len(), 1, "the map came home");
        assert_eq!(colony.maps[0].found_by, "9", "the map is the finder's");
        assert_eq!(colony.maps_found, 1);
        assert_eq!(
            (colony.scavenges, colony.scavenge_drought),
            (0, 0),
            "a leg is not a scavenge of its own"
        );
        // The same as one found on an ordinary scavenge: followed the same way, and no more held
        // than a scavenge would keep.
        let mut scavenged = Memories::open(None, "c");
        scavenged.back_from_scavenging(&[7, 9], &["tin_soldier"], &[9]);
        assert_eq!(scavenged.colony().maps, memories.colony().maps);
        for _ in 0..10 {
            memories.back_from_the_expedition(&home);
        }
        assert_eq!(
            memories.colony().maps.len(),
            crate::track::scavenging::MAPS_HELD
        );
    }

    #[test]
    fn a_book_from_before_expeditions_reads_as_none_yet() {
        let book: Book = serde_json::from_str(
            r#"{"version": 2, "colonies": {"c": {"visits": 3, "outings": 4}}}"#,
        )
        .unwrap();
        let colony = &book.colonies["c"];
        assert_eq!(colony.outings, 4);
        assert_eq!(colony.expeditions, 0);
        assert!(colony.furthest.is_none() && colony.far_places.is_empty());
        assert!(colony.expedition_pages.is_empty());
        // And nothing about expeditions is written until there has been one.
        let written = serde_json::to_string(colony).unwrap();
        assert!(!written.contains("expedition") && !written.contains("furthest"));
    }

    #[test]
    fn a_book_too_big_to_read_back_lets_go_of_the_colonies_seen_least_lately() {
        let dir = scratch("too-big");
        let mut memories = Memories::open(Some(&dir), "visiting");
        // A colony with a great many stories finished: well over a third of all the book holds.
        let big = |last_arrived: Option<i64>, tag: &str| ColonyMemories {
            stories: (0..5000)
                .map(|n| {
                    format!(
                        "org.example.{tag}/{n:06}-{}",
                        "a-story-with-a-long-name-".repeat(2)
                    )
                })
                .collect(),
            last_arrived,
            visits: 1,
            ..ColonyMemories::default()
        };
        let colonies = &mut memories.book.colonies;
        colonies.insert("visiting".into(), big(Some(10), "visiting"));
        colonies.insert("long-ago".into(), big(Some(20), "long-ago"));
        colonies.insert("never-stamped".into(), big(None, "never-stamped"));
        colonies.insert("lately".into(), big(Some(30), "lately"));
        memories.finished("p/s".into(), &[]);
        settle();
        let bytes = fs::read(dir.join(FILE)).unwrap();
        assert!(bytes.len() as u64 <= MAX_BYTES, "{} bytes", bytes.len());
        let again = Memories::open(Some(&dir), "visiting");
        let kept: Vec<&str> = again.book.colonies.keys().map(String::as_str).collect();
        assert_eq!(kept, ["lately", "visiting"]);
        assert!(again.colony().stories.contains("p/s"));
        assert_eq!(again.colony().stories.len(), 5001);
        // A visiting colony too big on its own is never written, nor the last book lost.
        let mut alone = Memories::open(Some(&dir), "visiting");
        alone
            .book
            .colonies
            .insert("visiting".into(), big(None, &"x".repeat(400)));
        alone.finished("p/t".into(), &[]);
        settle();
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), bytes);
        tidy(&dir);
    }

    #[test]
    fn a_book_packed_tight_is_copied_packed_tight_to_go_back_to() {
        let dir = scratch("tight-copy");
        let mut memories = Memories::open(Some(&dir), "c");
        // Short names, so laid out to read the book is half as big again as packed tight.
        memories.colony_mut().stories = (0..70_000).map(|n| format!("p/{n:05}")).collect();
        memories.finished("p/s".into(), &[]);
        settle();
        assert!(fs::metadata(dir.join(FILE)).unwrap().len() <= MAX_BYTES);
        Memories::open(Some(&dir), "c");
        assert!(fs::metadata(dir.join(LAST_GOOD)).unwrap().len() <= MAX_BYTES);
        fs::write(dir.join(FILE), b"not json at all").unwrap();
        let memories = Memories::open(Some(&dir), "c");
        assert_eq!(memories.trouble(), Some(Trouble::WentBack));
        assert_eq!(memories.colony().stories.len(), 70_001);
        tidy(&dir);
    }

    /// A Hilltop rearranged many times over writes the book off the window's thread, and what
    /// is read back once it has settled is the last arrangement.
    #[test]
    fn memories_kept_in_a_hurry_settle_as_the_last_one_kept() {
        let dir = scratch("hurry");
        let mut memories = Memories::open(Some(&dir), "c");
        for visit in 1..=50 {
            memories.arrived();
            assert_eq!(memories.colony().visits, visit);
        }
        settle();
        let written: Book = serde_json::from_slice(&fs::read(dir.join(FILE)).unwrap()).unwrap();
        assert_eq!(written.colonies["c"].visits, 50);
        assert_eq!(Memories::look(Some(&dir), "c").colony().visits, 50);
        tidy(&dir);
    }

    #[test]
    fn memories_only_looked_at_are_never_written() {
        let dir = scratch("looked-at");
        Memories::open(Some(&dir), "c").arrived();
        Memories::open(Some(&dir), "c").arrived();
        let before = fs::read(dir.join(FILE)).unwrap();
        let copy = fs::read(dir.join(LAST_GOOD)).unwrap();
        let mut looked = Memories::look(Some(&dir), "c");
        assert_eq!(looked.colony().visits, 2, "what is remembered shows");
        looked.arrived();
        looked.finished("p/s".into(), &["oak_acorn".into()]);
        looked.back_from_the_woods(&[7], &["acorn_stash"]);
        assert_eq!(looked.colony().visits, 3, "and lasts the visit");
        assert_eq!(
            fs::read(dir.join(FILE)).unwrap(),
            before,
            "but is never written"
        );
        assert_eq!(
            fs::read(dir.join(LAST_GOOD)).unwrap(),
            copy,
            "nor is the copy from the start of the last visit"
        );
        tidy(&dir);
    }

    #[test]
    fn an_unreadable_book_is_set_aside_not_lost() {
        let dir = scratch("unreadable");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), b"not json at all").unwrap();
        let memories = Memories::open(Some(&dir), "c");
        assert_eq!(memories.colony().visits, 0);
        assert_eq!(memories.trouble(), Some(Trouble::StartedAfresh));
        assert!(dir.join("memories.json.unreadable").exists());
        tidy(&dir);
    }

    #[test]
    fn an_unreadable_book_goes_back_to_the_copy_from_the_start_of_the_last_visit() {
        let dir = scratch("last-good");
        Memories::open(Some(&dir), "c").arrived();
        let mut second = Memories::open(Some(&dir), "c");
        assert_eq!(second.trouble(), None);
        second.arrived();
        second.back_from_the_woods(&[7], &["acorn_stash"]);
        settle();
        fs::write(dir.join(FILE), b"not json at all").unwrap();

        let memories = Memories::open(Some(&dir), "c");
        assert_eq!(memories.trouble(), Some(Trouble::WentBack));
        assert_eq!(memories.colony().visits, 1, "as the last visit began");
        assert!(memories.colony().satchel.is_empty());
        assert_eq!(
            fs::read(dir.join("memories.json.unreadable")).unwrap(),
            b"not json at all"
        );
        // And the copy gone back to is the book again, readable next time.
        let again = Memories::open(Some(&dir), "c");
        assert_eq!(again.trouble(), None);
        assert_eq!(again.colony().visits, 1);
        tidy(&dir);
    }

    #[test]
    fn a_book_from_a_newer_hill_is_left_just_as_it_is() {
        let dir = scratch("newer");
        fs::create_dir_all(&dir).unwrap();
        let newer = br#"{"version": 99, "colonies": {"c": {"visits": "forty"}}}"#;
        fs::write(dir.join(FILE), newer).unwrap();
        let mut memories = Memories::open(Some(&dir), "c");
        assert_eq!(memories.trouble(), Some(Trouble::Newer));
        memories.arrived();
        memories.back_from_the_woods(&[7], &["acorn_stash"]);
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), newer, "nothing written");
        assert!(!dir.join("memories.json.unreadable").exists());
        assert!(!dir.join(LAST_GOOD).exists());
        tidy(&dir);
    }

    #[test]
    fn an_unreadable_book_whose_only_copy_is_a_newer_hills_leaves_both_alone() {
        let dir = scratch("newer-last-good");
        fs::create_dir_all(&dir).unwrap();
        let newer = br#"{"version": 99, "colonies": {"c": {"visits": "forty"}}}"#;
        fs::write(dir.join(LAST_GOOD), newer).unwrap();
        fs::write(dir.join(FILE), b"not json at all").unwrap();
        let mut memories = Memories::open(Some(&dir), "c");
        assert_eq!(memories.trouble(), Some(Trouble::Newer));
        memories.arrived();
        memories.back_from_the_woods(&[7], &["acorn_stash"]);
        assert_eq!(
            fs::read(dir.join(LAST_GOOD)).unwrap(),
            newer,
            "the copy kept"
        );
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), b"not json at all");
        assert!(!dir.join("memories.json.unreadable").exists());
        tidy(&dir);
    }

    #[test]
    fn looking_at_the_memories_writes_nothing() {
        let dir = scratch("look");
        Memories::open(Some(&dir), "c").arrived();
        Memories::open(Some(&dir), "c").arrived();
        let kept = fs::read(dir.join(LAST_GOOD)).unwrap();
        let book = fs::read(dir.join(FILE)).unwrap();
        let looked = Memories::look(Some(&dir), "c");
        assert_eq!(looked.colony().visits, 2);
        assert_eq!(looked.trouble(), None);
        assert_eq!(
            fs::read(dir.join(LAST_GOOD)).unwrap(),
            kept,
            "the copy left as it was"
        );
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), book);

        fs::write(dir.join(FILE), b"not json at all").unwrap();
        assert_eq!(Memories::look(Some(&dir), "c").colony().visits, 0);
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), b"not json at all");
        assert!(!dir.join("memories.json.unreadable").exists());
        tidy(&dir);
    }

    #[test]
    fn a_book_set_aside_is_never_overwritten_by_the_next() {
        let dir = scratch("aside-twice");
        fs::create_dir_all(&dir).unwrap();
        // A book the disk let down: set aside, and a fresh one begun.
        let first = b"{\"version\": 2, \"colo";
        fs::write(dir.join(FILE), first).unwrap();
        Memories::open(Some(&dir), "c").arrived();
        // The fresh book is unreadable in its turn, with no good copy kept yet to go back to.
        fs::write(dir.join(FILE), b"not json at all").unwrap();
        assert_eq!(Memories::open(Some(&dir), "c").colony().visits, 0);
        assert_eq!(
            fs::read(dir.join("memories.json.unreadable")).unwrap(),
            first,
            "the first book set aside is still there"
        );
        assert_eq!(
            fs::read(dir.join("memories.json.unreadable-2")).unwrap(),
            b"not json at all"
        );
        tidy(&dir);
    }

    #[test]
    fn an_adventure_is_remembered_and_its_basket_kept_but_the_woods_records_are_left_alone() {
        let dir = scratch("adventure");
        let mut memories = Memories::open(Some(&dir), "colony");
        let home = AdventureHome {
            adventure: "org.example.pond/pond",
            finished: true,
            found: &[("acorn_stash", 7)],
            ..AdventureHome::default()
        };
        let new = memories.back_from_an_adventure(&home);
        assert_eq!(new, ["acorn_stash"]);
        memories.back_from_an_adventure(&AdventureHome {
            finished: false,
            ..home
        });
        let colony = memories.colony();
        let record = &colony.adventures["org.example.pond/pond"];
        assert_eq!((record.played, record.finished), (2, 1));
        assert_eq!(colony.satchel.get("acorn_stash"), Some(&2));
        assert_eq!(colony.expeditions, 0);
        assert!(colony.furthest.is_none() && colony.expedition_pages.is_empty());
    }
}
