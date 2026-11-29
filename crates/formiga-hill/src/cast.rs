//! The travellers as Hill knows them: each one ready to draw, and the facts about who it is and
//! how it gets on with the others, read once from the snapshot Desktop sent.
//!
//! How a pair gets on comes in two parts. Every trip carries Desktop's bands for each pair (how
//! fond, how familiar, how playful, how much they get under each other's feet). Since travel
//! version 8 a trip also says how each pair stands, in Desktop's own word for it (best friends,
//! rivals, shy of, …), and what one companion feels about another on its own account, wary or
//! cross. A trip from an older Desktop has only the bands, and Hill reads it exactly as it always
//! has; a word this build does not know is no particular standing. None of it is ever sent back.

use formiga_art::AccessoryArt;
use formiga_core::{AppearanceGenome, Creature};
use formiga_travel::{
    Band, Feeling, Standing, Trait, TravelError, TravelRole, TravelSnapshot, Traveler, TravelerId,
};

/// A traveller's id, as the rest of Hill passes it about.
pub type Id = u64;

pub struct Member {
    pub id: Id,
    pub name: String,
    /// Desktop's stand-in for the companion: its look, temperament, pace, habits and what it
    /// wears, for the art crate and anything else that reads a whole creature.
    pub creature: Creature,
    pub dress: Option<AccessoryArt>,
    pub traveler: Traveler,
}

impl Member {
    pub fn genome(&self) -> &AppearanceGenome {
        &self.creature.appearance
    }

    pub fn parent(&self) -> Option<Id> {
        match self.traveler.role {
            TravelRole::Adult => None,
            TravelRole::Mini { parent_id } => Some(parent_id.0),
        }
    }

    pub fn kind(&self) -> formiga_core::TemperamentKind {
        self.traveler.character.temperament.into()
    }

    pub fn axes(&self) -> formiga_core::Axes {
        self.traveler.character.axes.into()
    }

    pub fn has_habit(&self, habit: formiga_core::Habit) -> bool {
        self.traveler
            .habits
            .iter()
            .any(|own| formiga_core::Habit::from(*own) == habit)
    }

    /// Whether its profile shows this trait. Matched on Desktop's identifiers, which stay the
    /// same however Desktop words or translates a trait; a snapshot from a Desktop older than
    /// travel version 2 has only the words, and those are read back into identifiers.
    pub fn has_trait(&self, wanted: Trait) -> bool {
        let character = &self.traveler.character;
        if character.trait_ids.is_empty() {
            character
                .traits
                .iter()
                .any(|word| trait_named(word) == Some(wanted))
        } else {
            character.trait_ids.contains(&wanted)
        }
    }
}

/// A trait by its identifier (`night_owl`), or by Desktop's words for it (`Night owl`, `Brave`), as
/// packages written before identifiers name them; nothing, if it is no trait Hill knows.
pub fn trait_named(name: &str) -> Option<Trait> {
    let wanted: String = name
        .trim()
        .chars()
        .map(|c| match c {
            ' ' | '-' => '_',
            c => c.to_ascii_lowercase(),
        })
        .collect();
    Trait::ALL
        .iter()
        .copied()
        .find(|known| trait_id(*known) == wanted)
}

/// A trait's identifier, as packages write it.
pub fn trait_id(known: Trait) -> String {
    serde_json::to_value(known)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// How one pair gets on, under Hill's names for Desktop's bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bond {
    /// Desktop's affinity: how fond they are of each other.
    pub warmth: Band,
    pub familiarity: Band,
    pub playfulness: Band,
    /// Desktop's avoidance: how much they get under each other's feet.
    pub friction: Band,
}

pub struct Cast {
    pub snapshot: TravelSnapshot,
    pub members: Vec<Member>,
    /// The person's own "more time to catch": Hill's setting, not Desktop's, so it lives here
    /// beside what the trip brought rather than in it.
    pub gentle: bool,
}

impl Cast {
    /// Everyone on the train, ready for the stage. Fails only if Desktop sent a look this build
    /// cannot draw, which is a reason to refuse the trip rather than show someone wrong.
    pub fn new(snapshot: TravelSnapshot) -> Result<Self, TravelError> {
        let members = snapshot
            .travelers
            .iter()
            .map(|traveler| {
                Ok(Member {
                    id: traveler.id.0,
                    name: traveler.name.clone(),
                    creature: traveler.to_creature()?,
                    dress: traveler.accessory.map(|accessory| accessory.to_art()),
                    traveler: traveler.clone(),
                })
            })
            .collect::<Result<_, TravelError>>()?;
        Ok(Self {
            snapshot,
            members,
            gentle: false,
        })
    }

    pub fn reduce_motion(&self) -> bool {
        self.snapshot.presentation.reduce_motion
    }

    pub fn member(&self, id: Id) -> Option<&Member> {
        self.members.iter().find(|member| member.id == id)
    }

    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.members.iter().map(|member| member.id)
    }

    /// Its closest friend among `candidates`: the warmest bond not outweighed by friction, and
    /// nobody it is strained with just now.
    pub fn closest_friend(&self, id: Id, candidates: impl IntoIterator<Item = Id>) -> Option<Id> {
        candidates
            .into_iter()
            .filter(|&other| other != id && !self.strained(id, other))
            .filter_map(|other| self.bond(id, other).map(|bond| (other, bond)))
            .filter(|(_, bond)| bond.warmth >= Band::Medium && bond.friction < bond.warmth)
            .max_by_key(|(other, bond)| (bond.warmth, bond.familiarity, std::cmp::Reverse(*other)))
            .map(|(other, _)| other)
    }

    /// Someone among `candidates` it plays with, and is not strained with just now: a wary one
    /// does not go looking for whoever it is shy of, nor a cross one for whoever it is cross
    /// with, and neither is sought out by them.
    pub fn playmate(&self, id: Id, candidates: impl IntoIterator<Item = Id>) -> Option<Id> {
        candidates
            .into_iter()
            .filter(|&other| other != id && !self.strained(id, other))
            .filter_map(|other| self.bond(id, other).map(|bond| (other, bond)))
            .filter(|(_, bond)| bond.playfulness >= Band::Medium && bond.friction <= bond.warmth)
            .max_by_key(|(other, bond)| (bond.playfulness, bond.warmth, std::cmp::Reverse(*other)))
            .map(|(other, _)| other)
    }

    /// Whether a pair are close friends: fond of each other, with nothing between them just now.
    pub fn close(&self, a: Id, b: Id) -> bool {
        self.bond(a, b)
            .is_some_and(|bond| bond.warmth >= Band::High)
            && !self.strained(a, b)
    }

    /// Whether a party is two close friends.
    pub fn close_pair(&self, party: &[Id]) -> bool {
        match party {
            [a, b] => self.close(*a, *b),
            _ => false,
        }
    }

    /// Whether a pair rubs each other up the wrong way enough to keep apart: by their bands, or
    /// because Desktop says the two keep apart.
    pub fn at_odds(&self, a: Id, b: Id) -> bool {
        self.bond(a, b)
            .is_some_and(|bond| bond.friction >= Band::Medium && bond.friction > bond.warmth)
            || self.standing(a, b).map(|(standing, _)| standing) == Some(Standing::KeepApart)
    }

    /// Whether something is between the two just now that shows: one shy of or cross with the
    /// other, rivals, or a pair who keep apart. Such a pair is not paired up, teamed or counted
    /// as close however fond the bands say they are. Always false for a trip from before travel
    /// version 8. A pair Desktop only calls given to squabbling is not strained: that is too
    /// little to show on either of them.
    pub fn strained(&self, a: Id, b: Id) -> bool {
        let shows = matches!(
            self.standing(a, b),
            Some((
                Standing::KeepApart | Standing::Rivals | Standing::ShyOf | Standing::CrossWith,
                _
            ))
        );
        shows || self.feeling(a, b).is_some() || self.feeling(b, a).is_some()
    }

    /// Whether the two are rivals: a playful pair cross with each other both ways, who never pass
    /// up a contest and are best put on opposite sides.
    pub fn rivals(&self, a: Id, b: Id) -> bool {
        self.standing(a, b).map(|(standing, _)| standing) == Some(Standing::Rivals)
    }

    /// Whether the two don't get on: at odds by their bands, or with something between them that
    /// shows.
    pub fn dont_get_on(&self, a: Id, b: Id) -> bool {
        self.at_odds(a, b) || self.strained(a, b)
    }

    /// Whether `who` keeps its distance from `other`: the pair is at odds, or `who` is wary of
    /// `other`, whether or not `other` feels anything back.
    pub fn keeps_away(&self, who: Id, other: Id) -> bool {
        self.at_odds(who, other)
            || self
                .feeling(who, other)
                .is_some_and(|feeling| feeling.wariness >= Band::Medium)
            || self.standing(who, other) == Some((Standing::ShyOf, Some(who)))
    }

    /// How two stand, in Desktop's word for it, with who feels it for a one-sided one. `None` for
    /// a trip from before travel version 8, a pair Desktop said nothing about, or a word this
    /// build does not know.
    pub fn standing(&self, a: Id, b: Id) -> Option<(Standing, Option<Id>)> {
        if a == b {
            return None;
        }
        self.snapshot
            .standing(TravelerId(a), TravelerId(b))
            .filter(|pair| pair.standing != Standing::Unknown)
            .map(|pair| (pair.standing, pair.felt_by.map(|who| who.0)))
    }

    /// What `who` feels about `other` on its own account, where it shows.
    pub fn feeling(&self, who: Id, other: Id) -> Option<&Feeling> {
        self.snapshot.feeling(TravelerId(who), TravelerId(other))
    }

    /// How `first` and `second` stand, as a sentence: "Pip and Moss are rivals", "Fern is shy of
    /// Pip". A one-sided standing is said from the side of whoever feels it, whichever way round
    /// the two are named. `None` where nothing is known.
    pub fn standing_said(&self, first: Id, second: Id, past: bool) -> Option<String> {
        let (standing, felt_by) = self.standing(first, second)?;
        let name = |id: Id| self.member(id).map(|member| member.name.as_str());
        let (one, other) = match felt_by {
            Some(who) if who == second => (name(second)?, name(first)?),
            _ => (name(first)?, name(second)?),
        };
        said(standing, one, other, past)
    }

    pub fn bond(&self, a: Id, b: Id) -> Option<Bond> {
        let (low, high) = if a < b { (a, b) } else { (b, a) };
        self.snapshot
            .relationships
            .iter()
            .find(|pair| pair.a == TravelerId(low) && pair.b == TravelerId(high))
            .map(|pair| Bond {
                warmth: pair.affinity,
                familiarity: pair.familiarity,
                playfulness: pair.playfulness,
                friction: pair.avoidance,
            })
    }
}

/// How a pair stands, as a sentence about the two: `one` is whoever feels a one-sided standing.
/// In the past tense for what Hill keeps in its journal. `None` for a word this build does not
/// know.
pub fn said(standing: Standing, one: &str, other: &str, past: bool) -> Option<String> {
    let (is, are) = if past { ("was", "were") } else { ("is", "are") };
    Some(match standing {
        Standing::KeepApart if past => format!("{one} and {other} kept apart"),
        Standing::KeepApart => format!("{one} and {other} keep apart"),
        Standing::Rivals => format!("{one} and {other} {are} rivals"),
        Standing::ShyOf => format!("{one} {is} shy of {other}"),
        Standing::CrossWith => format!("{one} {is} cross with {other}"),
        Standing::Squabbles if past => format!("{one} and {other} squabbled"),
        Standing::Squabbles => format!("{one} and {other} squabble"),
        Standing::BestFriends => format!("{one} and {other} {are} best friends"),
        Standing::Mischief if past => format!("{one} and {other} got up to mischief"),
        Standing::Mischief => format!("{one} and {other} get up to mischief"),
        Standing::OddCouple => format!("{one} and {other} {are} an odd couple"),
        Standing::Cozy => format!("{one} and {other} {are} cozy together"),
        Standing::Playmates => format!("{one} and {other} {are} playmates"),
        Standing::WarmingUp => format!("{one} and {other} {are} warming up to each other"),
        Standing::Polite => format!("{one} and {other} {are} polite with each other"),
        Standing::Unknown => return None,
    })
}

/// Desktop's sample colony, ready to play: where most tests start.
#[cfg(test)]
pub fn sample() -> Cast {
    Cast::new(formiga_travel::sample::snapshot()).unwrap()
}

/// Desktop's sample colony with how some pairs stand and what some feel, as a trip of travel
/// version 8 carries them: `standings` as (one, other, standing, felt by), and `feelings` as
/// (who, about, wariness, irritation). Every other pair's standing is left out, as an older
/// Desktop's would be.
#[cfg(test)]
pub fn standing_sample(
    tune: impl Fn(&mut TravelSnapshot),
    standings: &[(usize, usize, Standing, Option<usize>)],
    feelings: &[(usize, usize, Band, Band)],
) -> Cast {
    use formiga_travel::TravelStanding;
    let mut snapshot = formiga_travel::sample::snapshot();
    tune(&mut snapshot);
    let id = |index: usize| snapshot.travelers[index].id;
    snapshot.standings = standings
        .iter()
        .map(|&(one, other, standing, felt_by)| TravelStanding {
            a: id(one).min(id(other)),
            b: id(one).max(id(other)),
            standing,
            felt_by: felt_by.map(id),
        })
        .collect();
    snapshot.feelings = feelings
        .iter()
        .map(|&(who, about, wariness, irritation)| Feeling {
            who: id(who),
            about: id(about),
            wariness,
            irritation,
        })
        .collect();
    Cast::new(snapshot).unwrap()
}

/// Makes every pair of the sample fond and playful, with nothing in the way, so a test can see
/// what a standing alone changes.
#[cfg(test)]
pub fn all_fond(snapshot: &mut TravelSnapshot) {
    for pair in &mut snapshot.relationships {
        pair.affinity = Band::High;
        pair.familiarity = Band::High;
        pair.playfulness = Band::High;
        pair.avoidance = Band::None;
    }
}

/// The traveller called `name`, for a test that needs a particular one of the sample.
#[cfg(test)]
pub fn named(cast: &Cast, name: &str) -> Id {
    cast.members
        .iter()
        .find(|member| member.name == name)
        .unwrap_or_else(|| panic!("no {name} in the sample"))
        .id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trait_is_named_by_its_identifier_or_by_desktops_words() {
        for name in ["night_owl", "Night owl", " NIGHT-OWL "] {
            assert_eq!(trait_named(name), Some(Trait::NightOwl), "{name}");
        }
        assert_eq!(trait_named("Brave"), Some(Trait::Brave));
        assert_eq!(trait_named("food_motivated"), Some(Trait::FoodMotivated));
        assert_eq!(trait_named("Nonexistent"), None);
        for known in Trait::ALL {
            assert_eq!(trait_named(&trait_id(known)), Some(known));
        }
    }

    /// PACKAGES.md lists every trait a story can name: exactly Desktop's, in Desktop's order.
    #[test]
    fn the_package_guide_lists_every_trait() {
        let guide = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/PACKAGES.md"),
        )
        .unwrap()
        .replace("\r\n", "\n");
        let start = guide.find("The traits are:").expect("no list of traits");
        let list: String = guide[start..]
            .lines()
            .skip(2)
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let listed: Vec<&str> = list
            .split(", ")
            .map(|name| name.trim().trim_matches('`'))
            .collect();
        let known: Vec<String> = Trait::ALL.iter().map(|known| trait_id(*known)).collect();
        assert_eq!(listed, known);
    }

    #[test]
    fn traits_match_on_identifiers_and_on_words_from_an_older_desktop() {
        let mut snapshot = formiga_travel::sample::snapshot();
        let character = &mut snapshot.travelers[0].character;
        // Identifiers win: the words are only for showing, and may be worded any way.
        character.traits = vec!["Shy".into()];
        character.trait_ids = vec![Trait::Brave];
        let cast = Cast::new(snapshot.clone()).unwrap();
        assert!(cast.members[0].has_trait(Trait::Brave));
        assert!(!cast.members[0].has_trait(Trait::Shy));
        // A Desktop before travel version 2 sends only the words.
        let character = &mut snapshot.travelers[0].character;
        character.traits = vec!["Night owl".into()];
        character.trait_ids = Vec::new();
        let cast = Cast::new(snapshot).unwrap();
        assert!(cast.members[0].has_trait(Trait::NightOwl));
    }

    /// A companion reshaped in Formiga Farm comes up the hill as itself, not as the nearest
    /// companion: the same creatures, not lookalikes.
    #[test]
    fn a_farm_creature_arrives_as_its_own_form() {
        use formiga_art::{BodyClip, CreatureRenderer};
        use formiga_core::ActionKind;
        let snapshot = formiga_travel::project_colony(
            &formiga_travel::sample::farm_colony(3),
            formiga_travel::SessionId::parse(formiga_travel::sample::SESSION).unwrap(),
            formiga_travel::sample::MADE,
            "sample colony",
        )
        .unwrap();
        let cast = Cast::new(snapshot).unwrap();
        let sculpted: Vec<_> = cast
            .members
            .iter()
            .filter(|member| member.creature.appearance.sculpt.is_some())
            .collect();
        assert_eq!(sculpted.len(), 1);
        let genome = &sculpted[0].creature.appearance;
        let clip = BodyClip::Action(ActionKind::Idle);
        let drawn = CreatureRenderer::render_body_frame(genome, clip, 0, false);
        let lookalike = formiga_core::AppearanceGenome {
            sculpt: None,
            ..genome.clone()
        };
        let instead = CreatureRenderer::render_body_frame(&lookalike, clip, 0, false);
        assert!(drawn.canvas.alpha_bounds().is_some());
        assert_ne!(drawn.canvas, instead.canvas);
    }

    /// A companion generated or restyled with Desktop 0.69.1's anatomy (antlers, ear tufts, a
    /// ruff, a brushy tail tip, a plume) comes up the hill with it: the trip asks for travel
    /// version 7, the hill reads it, and draws the parts rather than the companion without them.
    #[test]
    fn a_companion_with_anatomy_arrives_wearing_it() {
        use formiga_art::{BodyClip, CreatureRenderer};
        use formiga_core::{ActionKind, Anatomy};
        let mut colony = formiga_travel::sample::colony(3);
        let (index, design) = colony
            .creatures
            .iter()
            .enumerate()
            .find_map(|(index, creature)| {
                let design = creature.appearance.design?;
                Anatomy::Ruff.fits(&design).then_some((index, design))
            })
            .expect("the sample colony has a companion that can wear a ruff");
        let worn = [Anatomy::Antlers, Anatomy::Ruff, Anatomy::Plume]
            .into_iter()
            .fold(design, |design, part| part.put_on(design, [240, 230, 210]));
        assert!(worn.details.has_anatomy());
        colony.creatures[index].appearance.design = Some(worn);
        let id = colony.creatures[index].id;

        let snapshot = formiga_travel::project_colony(
            &colony,
            formiga_travel::SessionId::parse(formiga_travel::sample::SESSION).unwrap(),
            formiga_travel::sample::MADE,
            "sample colony",
        )
        .unwrap();
        assert_eq!(snapshot.min_reader_version, 7);
        // Read back as the hill reads a trip it is handed.
        let bytes = formiga_travel::encode(&snapshot).unwrap();
        let snapshot: formiga_travel::TravelSnapshot = formiga_travel::decode(&bytes).unwrap();
        let cast = Cast::new(snapshot).unwrap();
        let member = cast
            .members
            .iter()
            .find(|member| member.creature.id == id)
            .unwrap();
        let genome = &member.creature.appearance;
        assert_eq!(genome.design, Some(worn));

        let clip = BodyClip::Action(ActionKind::Idle);
        let drawn = CreatureRenderer::render_body_frame(genome, clip, 0, false);
        let without = formiga_core::AppearanceGenome {
            design: Some(design),
            ..genome.clone()
        };
        let instead = CreatureRenderer::render_body_frame(&without, clip, 0, false);
        assert!(drawn.canvas.alpha_bounds().is_some());
        assert_ne!(drawn.canvas, instead.canvas);
    }

    #[test]
    fn everyone_in_the_sample_can_be_drawn() {
        let cast = Cast::new(formiga_travel::sample::snapshot()).unwrap();
        assert_eq!(cast.members.len(), cast.snapshot.travelers.len());
        for member in &cast.members {
            assert_eq!(member.creature.id, member.id);
            assert_eq!(member.name, member.creature.name);
        }
    }

    #[test]
    fn bonds_read_the_same_whichever_way_round() {
        let cast = Cast::new(formiga_travel::sample::snapshot()).unwrap();
        let ids: Vec<_> = cast.ids().collect();
        let (a, b) = (ids[0], ids[1]);
        assert!(cast.bond(a, b).is_some());
        assert_eq!(cast.bond(a, b), cast.bond(b, a));
        assert_eq!(cast.bond(a, a), None);
    }

    /// A trip from before travel version 8 says nothing of standings or feelings, and Hill
    /// reads it as it always has: by the bands alone.
    #[test]
    fn a_trip_without_standings_is_read_by_its_bands_as_before() {
        let mut snapshot = formiga_travel::sample::snapshot();
        snapshot.standings.clear();
        snapshot.feelings.clear();
        let cast = Cast::new(snapshot).unwrap();
        let ids: Vec<_> = cast.ids().collect();
        for &a in &ids {
            for &b in &ids {
                assert!(!cast.strained(a, b) && !cast.rivals(a, b));
                assert_eq!(cast.standing(a, b), None);
                assert_eq!(cast.standing_said(a, b, false), None);
                let bond = cast.bond(a, b);
                assert_eq!(
                    cast.close(a, b),
                    bond.is_some_and(|b| b.warmth >= Band::High)
                );
                let odds =
                    bond.is_some_and(|b| b.friction >= Band::Medium && b.friction > b.warmth);
                assert_eq!(cast.at_odds(a, b), odds);
                assert_eq!(cast.dont_get_on(a, b), odds);
                assert_eq!(cast.keeps_away(a, b), odds);
            }
        }
    }

    #[test]
    fn a_standing_this_build_does_not_know_is_no_particular_standing() {
        let cast = standing_sample(all_fond, &[(1, 2, Standing::Unknown, Some(1))], &[]);
        let (a, b) = (cast.members[1].id, cast.members[2].id);
        assert_eq!(cast.standing(a, b), None);
        assert!(!cast.strained(a, b) && !cast.keeps_away(a, b));
        assert!(cast.close(a, b), "the bands alone say they are close");
    }

    #[test]
    fn a_shy_one_keeps_its_distance_and_neither_seeks_the_other_out() {
        let cast = standing_sample(
            all_fond,
            &[(1, 2, Standing::ShyOf, Some(1))],
            &[(1, 2, Band::Medium, Band::None)],
        );
        let (shy, other) = (cast.members[1].id, cast.members[2].id);
        assert!(cast.strained(shy, other) && cast.strained(other, shy));
        assert!(!cast.close(shy, other));
        assert!(cast.keeps_away(shy, other), "the shy one keeps away");
        assert!(!cast.keeps_away(other, shy), "the other has no idea");
        assert!(!cast.at_odds(shy, other));
        for (one, two) in [(shy, other), (other, shy)] {
            assert_ne!(cast.closest_friend(one, [two]), Some(two));
            assert_ne!(cast.playmate(one, [two]), Some(two));
        }
        // Everyone else is still everyone's friend.
        let third = cast.members[3].id;
        assert_eq!(cast.closest_friend(shy, [other, third]), Some(third));
        let (one, two) = (&cast.members[1].name, &cast.members[2].name);
        let said = format!("{one} is shy of {two}");
        assert_eq!(cast.standing_said(shy, other, false), Some(said.clone()));
        assert_eq!(
            cast.standing_said(other, shy, false),
            Some(said),
            "said from the shy side"
        );
    }

    #[test]
    fn a_cross_one_turns_down_company_without_keeping_away() {
        let cast = standing_sample(
            all_fond,
            &[(1, 2, Standing::CrossWith, Some(2))],
            &[(2, 1, Band::None, Band::High)],
        );
        let (a, cross) = (cast.members[1].id, cast.members[2].id);
        assert_ne!(cast.closest_friend(cross, [a]), Some(a));
        assert_ne!(cast.playmate(a, [cross]), Some(cross));
        assert!(!cast.keeps_away(cross, a) && !cast.keeps_away(a, cross));
        assert!(cast.dont_get_on(a, cross) && !cast.close(a, cross));
        assert_eq!(
            cast.standing_said(a, cross, true),
            Some(format!(
                "{} was cross with {}",
                cast.members[2].name, cast.members[1].name
            ))
        );
    }

    #[test]
    fn rivals_are_not_teamed_and_a_pair_that_keeps_apart_is_at_odds() {
        let cast = standing_sample(
            all_fond,
            &[
                (1, 2, Standing::Rivals, None),
                (3, 4, Standing::KeepApart, None),
                (1, 3, Standing::Squabbles, None),
                (2, 4, Standing::BestFriends, None),
            ],
            &[],
        );
        let id = |index: usize| cast.members[index].id;
        assert!(cast.rivals(id(1), id(2)) && cast.rivals(id(2), id(1)));
        assert!(cast.dont_get_on(id(1), id(2)) && !cast.close(id(1), id(2)));
        assert!(!cast.at_odds(id(1), id(2)), "rivals seek each other out");
        assert!(cast.at_odds(id(3), id(4)) && cast.keeps_away(id(4), id(3)));
        // Squabbling is too little to show on either: still friends.
        assert!(!cast.strained(id(1), id(3)) && cast.close(id(1), id(3)));
        assert!(cast.close(id(2), id(4)));
        assert_eq!(
            cast.standing_said(id(2), id(4), false),
            Some(format!(
                "{} and {} are best friends",
                cast.members[2].name, cast.members[4].name
            ))
        );
    }

    #[test]
    fn every_standing_this_build_knows_is_said_both_ways_and_unknown_is_not() {
        use Standing::*;
        for standing in [
            KeepApart,
            Rivals,
            ShyOf,
            CrossWith,
            Squabbles,
            BestFriends,
            Mischief,
            OddCouple,
            Cozy,
            Playmates,
            WarmingUp,
            Polite,
        ] {
            for past in [false, true] {
                let line = said(standing, "Pip", "Moss", past).unwrap();
                assert!(line.starts_with("Pip ") && line.contains("Moss"), "{line}");
            }
        }
        assert_eq!(said(Unknown, "Pip", "Moss", false), None);
    }

    #[test]
    fn minis_know_their_parents() {
        let cast = Cast::new(formiga_travel::sample::snapshot()).unwrap();
        for member in &cast.members {
            if let Some(parent) = member.parent() {
                assert!(
                    cast.member(parent).is_some(),
                    "{} came without its adult",
                    member.name
                );
            }
        }
    }
}
