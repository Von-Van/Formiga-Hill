//! A playground: any place at the Hill where the colony is free to play.
//!
//! Nobody here follows a script. Each traveller decides for itself what to do next from who it
//! is (see `character`): wanders, sits down, naps in the shade, shows off, or goes to see a
//! friend, plays with a playmate, or trails after its parent, all read from what Desktop sent.
//! Pairs that rub each other the wrong way keep their distance. The person at the Hill can pet
//! anyone, or hold out a snack or a toy, and each answers in its own way. A story or a game can
//! take some of them out of free play for a while and direct them instead.
//!
//! What differs from place to place is its `Layout`: where anyone may stand, its named spots,
//! somewhere to sit and somewhere shady, and the way in. Props stand on the ground among the
//! colony and are drawn in depth order with them, so someone can be behind a barrel.

use crate::actor::{Actor, Step, Whereabouts};
use crate::cast::{Cast, Id};
use crate::character::{Brushing, Character, Company, Cue, Idea, Offer};
use crate::cues::{Look, draw_cue};
use crate::daylight::{Daylight, Nightlights};
use crate::dice::Dice;
use crate::finds::Use;
use crate::paint::blit;
use formiga_art::{Canvas, GazeDirection};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// How much a creature warms to the person with each kindness, and how far, over one visit.
const TRUST_STEP: f32 = 0.15;
const MAX_TRUST: f32 = 0.6;
/// How close two companions stand when one goes to see the other.
const BESIDE: f32 = 26.0;
/// How far in front of someone another must stand not to be drawn over them.
const CROWDED_DEPTH: f32 = 12.0;
/// How much stroking, in pixels of brush across a companion, grooms it till it shines.
const GROOMING: f32 = 260.0;
/// How long after the last stroke a companion being groomed gets on with its day.
const BRUSH_PATIENCE: f32 = 1.5;
/// How long a prop shakes when someone looks behind it.
const RUSTLE_SECS: f32 = 0.35;

/// A rectangle of ground: left, top, right, bottom.
pub type Patch = (f32, f32, f32, f32);

/// What makes one playground different from another.
#[derive(Clone, Copy)]
pub struct Layout {
    /// Whether someone can stand here.
    pub walkable: fn(f32, f32) -> bool,
    /// The ground anyone might be sent to, for choosing spots in.
    pub ground: Patch,
    /// Named spots a story can send someone to.
    pub spots: &'static [(&'static str, (f32, f32))],
    /// Somewhere to sit, if there is one.
    pub seats: Option<Patch>,
    /// Somewhere shady to nap, if there is one.
    pub shade: Option<Patch>,
    /// Where the colony comes in from, one after another, offset by `entrance_step` each.
    pub entrance: (f32, f32),
    pub entrance_step: (f32, f32),
}

impl Layout {
    /// The nearest place someone can stand to `(x, y)`, looking up and down the same column.
    fn nearest(&self, x: f32, y: f32) -> (f32, f32) {
        let (left, top, right, bottom) = self.ground;
        let x = x.clamp(left, right);
        let y = y.clamp(top, bottom);
        for step in 0..200 {
            for candidate in [y + step as f32, y - step as f32] {
                if (self.walkable)(x, candidate) {
                    return (x, candidate);
                }
            }
        }
        (x, y)
    }
}

/// Something standing on the ground that anyone further back is hidden behind.
#[derive(Clone)]
pub struct Prop {
    pub sprite: Canvas,
    /// The top-left corner of the sprite in the scene.
    pub at: (i32, i32),
    /// The row where it meets the ground: whoever stands above this is behind it.
    pub base: f32,
    rustled: f32,
}

impl Prop {
    pub fn new(sprite: Canvas, at: (i32, i32), base: f32) -> Self {
        Self {
            sprite,
            at,
            base,
            rustled: f32::MIN,
        }
    }

    /// The opaque part of the prop in scene pixels, inclusive.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let (left, top, right, bottom) = self.sprite.alpha_bounds().unwrap_or((0, 0, 0, 0));
        (
            self.at.0 + left as i32,
            self.at.1 + top as i32,
            self.at.0 + right as i32,
            self.at.1 + bottom as i32,
        )
    }
}

#[derive(Clone, Copy)]
enum Ground {
    Anywhere,
    Seats,
    Shade,
}

/// How each traveller has warmed to the person over the visit, on every ground alike: a pat on
/// the green still counts at the Fairground. Never kept: the next visit starts fresh, and nothing
/// is lost by staying away.
#[derive(Default)]
pub struct Trust {
    warmed: HashMap<Id, f32>,
    /// Who was last offered what, and how many times running.
    streak: Option<(Id, Offer, u32)>,
}

/// Something on the ground worth going over to: where to stand, which way to face, and what to do
/// there.
#[derive(Clone, Copy, Debug)]
pub struct Attraction {
    pub stand: (f32, f32),
    pub facing_x: f32,
    pub use_: Use,
}

/// How often someone setting off to wander goes to an attraction instead, if there are any.
const ATTRACTED: f32 = 0.45;

pub struct Playground {
    layout: Layout,
    backdrop: Canvas,
    /// What stands in front of everyone, cut down to what is painted, and where it goes.
    foreground: (Canvas, (i32, i32)),
    props: Vec<Prop>,
    /// Small things that move about on their own, drawn in depth order with everyone but never
    /// part of the place with nobody in it: bugs in the meadow.
    fliers: Vec<Prop>,
    /// Things set out in the place that change as a game goes, drawn in depth order with everyone
    /// and lit by its lamps after dark as the place itself is: the prizes on the hoopla counter.
    fixtures: Vec<Prop>,
    attractions: Vec<Attraction>,
    actors: Vec<Actor>,
    dice: Dice,
    clock: f32,
    pointer: Option<(f32, f32)>,
    reduce_motion: bool,
    gentle: bool,
    /// Those taken out of free play by a story or a game.
    reserved: Vec<Id>,
    /// Whoever's line is on show, with a speech bubble over their head.
    speaker: Option<Id>,
    /// What shines here after dark, and the hour's light, laid over everything composed.
    nightlights: Option<Nightlights>,
    daylight: Daylight,
    /// The backdrop with the props standing on it: the place with nobody in it, which is where a
    /// lamp may shine.
    still: Canvas,
    /// The same with what is set out standing in it, which is where a lamp may shine when
    /// anything is: painted when first wanted after either changes.
    still_set_out: Option<Canvas>,
    /// Who has been brushed, and how far the grooming has got.
    brushing: HashMap<Id, Grooming>,
    /// Counts each change to what is set out or painted here, for telling frames apart.
    version: u64,
}

/// One companion's grooming: how far it has got, from 0 to 1, when the last stroke was, and
/// whether it is still keeping still for it.
#[derive(Clone, Copy, Debug)]
struct Grooming {
    progress: f32,
    last: f32,
    held: bool,
}

impl Playground {
    /// The colony arrives by the layout's way in, unless motion is reduced, in which case
    /// everyone is simply there.
    pub fn new(
        cast: &Cast,
        now: f32,
        layout: Layout,
        backdrop: Canvas,
        foreground: Canvas,
        props: Vec<Prop>,
    ) -> Self {
        let everyone: Vec<Id> = cast.ids().collect();
        Self::with_members(cast, &everyone, now, layout, backdrop, foreground, props)
    }

    /// As `new`, with only some of the colony: those who came along.
    pub fn with_members(
        cast: &Cast,
        ids: &[Id],
        now: f32,
        layout: Layout,
        backdrop: Canvas,
        foreground: Canvas,
        props: Vec<Prop>,
    ) -> Self {
        let reduce_motion = cast.reduce_motion();
        let gentle = cast.gentle;
        let members: Vec<_> = cast
            .members
            .iter()
            .filter(|member| ids.contains(&member.id))
            .collect();
        let count = members.len().max(1);
        let seed = ids
            .iter()
            .fold(0x6772_6565_6e00, |seed, id| seed ^ id.rotate_left(17));
        let (left, top, right, bottom) = layout.ground;
        let actors = members
            .into_iter()
            .enumerate()
            .map(|(index, member)| {
                let share = (index as f32 + 0.5) / count as f32;
                let home = layout.nearest(
                    left + 60.0 + (right - left - 100.0) * share,
                    top + (bottom - top) * (0.3 + (index % 3) as f32 * 0.2),
                );
                if reduce_motion {
                    Actor::new(member, home, index % 2 == 0, true)
                } else {
                    let start = (
                        layout.entrance.0 + layout.entrance_step.0 * index as f32,
                        layout.entrance.1 + layout.entrance_step.1 * (index % 2) as f32,
                    );
                    let facing_right = home.0 > start.0;
                    let mut actor = Actor::new(member, start, facing_right, false);
                    actor.begin(now, [Step::Walk { to: home }]);
                    actor
                }
            })
            .collect();
        Self {
            layout,
            backdrop,
            foreground: crate::paint::trimmed(&foreground),
            props,
            fliers: Vec::new(),
            fixtures: Vec::new(),
            attractions: Vec::new(),
            actors,
            dice: Dice::new(seed),
            clock: now,
            pointer: None,
            reduce_motion,
            gentle,
            reserved: Vec::new(),
            speaker: None,
            nightlights: None,
            daylight: Daylight::default(),
            still: Canvas::new(1, 1),
            still_set_out: None,
            brushing: HashMap::new(),
            version: 0,
        }
        .stilled()
    }

    /// Paints the place as it stands with nobody in it.
    fn stilled(mut self) -> Self {
        self.still_life();
        self
    }

    fn still_life(&mut self) {
        let mut still = self.backdrop.clone();
        let mut props: Vec<&Prop> = self.props.iter().collect();
        props.sort_by(|a, b| a.base.total_cmp(&b.base));
        for prop in props {
            blit(&mut still, &prop.sprite, prop.at.0, prop.at.1);
        }
        self.still = still;
        self.still_set_out = None;
    }

    pub fn reduce_motion(&self) -> bool {
        self.reduce_motion
    }

    /// Whether the person has asked for more time to catch things: the Woods' timing is gentler,
    /// and nothing else changes.
    pub fn gentle(&self) -> bool {
        self.gentle
    }

    /// What shines here after dark: without it, the place is always as painted.
    pub fn set_nightlights(&mut self, nightlights: Nightlights) {
        self.nightlights = Some(nightlights);
        self.version += 1;
    }

    /// The hour's light, laid over everything this place composes.
    pub fn set_daylight(&mut self, daylight: Daylight) {
        self.daylight = daylight;
    }

    /// The hour's light, as last laid over this place.
    #[cfg(test)]
    pub fn daylight(&self) -> Daylight {
        self.daylight
    }

    /// What lies behind everyone: the place as painted, with nobody in it.
    pub fn backdrop(&self) -> &Canvas {
        &self.backdrop
    }

    /// Repaints what lies behind everyone, as when the Hilltop seen on the skyline changes.
    pub fn set_backdrop(&mut self, backdrop: Canvas) {
        self.backdrop = backdrop;
        self.still_life();
        self.version += 1;
    }

    /// Repaints what lies behind everyone and the night sky over it together, as when the Hilltop
    /// seen on the skyline changes, so the stars never come out over anything new on it.
    pub fn set_backdrop_and_sky(&mut self, backdrop: Canvas, sky: Canvas) {
        if let Some(nightlights) = &mut self.nightlights {
            nightlights.sky = sky;
        }
        self.set_backdrop(backdrop);
    }

    /// The night sky as it stands, for tests: `None` for a place that is always as painted.
    #[cfg(test)]
    pub fn night_sky(&self) -> Option<&Canvas> {
        self.nightlights
            .as_ref()
            .map(|nightlights| &nightlights.sky)
    }

    /// Changes what stands on the ground, as when something is placed on the Hilltop.
    pub fn set_props(&mut self, props: Vec<Prop>) {
        self.props = props;
        self.still_life();
        self.version += 1;
    }

    /// Places what is flying about this moment, each standing on its own row.
    pub fn set_fliers(&mut self, fliers: Vec<Prop>) {
        if !same_props(&fliers, &self.fliers) {
            self.version += 1;
        }
        self.fliers = fliers;
    }

    /// Sets out what stands in the place this moment, lit as the place is after dark.
    pub fn set_fixtures(&mut self, fixtures: Vec<Prop>) {
        if !same_props(&fixtures, &self.fixtures) {
            self.still_set_out = None;
            self.version += 1;
        }
        self.fixtures = fixtures;
    }

    /// Changes what is worth going over to.
    pub fn set_attractions(&mut self, attractions: Vec<Attraction>) {
        self.attractions = attractions;
    }

    /// Takes these travellers out of free play.
    pub fn reserve(&mut self, ids: Vec<Id>) {
        self.reserved = ids;
    }

    /// Gives everyone back to free play.
    pub fn release(&mut self) {
        self.reserved.clear();
        self.speaker = None;
    }

    pub fn set_speaker(&mut self, speaker: Option<Id>) {
        self.speaker = speaker;
    }

    /// Has a traveller start on `steps`, dropping whatever it was doing.
    pub fn direct(&mut self, id: Id, steps: Vec<Step>, now: f32) {
        if let Some(index) = self.index_of(id) {
            self.actors[index].begin(now, steps);
        }
    }

    /// Whether a traveller still has something to finish.
    /// Whether a traveller is on its way somewhere right now.
    pub fn walking(&self, id: Id) -> bool {
        self.index_of(id)
            .is_some_and(|index| self.actors[index].walking())
    }

    pub fn busy(&self, id: Id) -> bool {
        self.index_of(id)
            .is_some_and(|index| !self.actors[index].is_idle())
    }

    pub fn character(&self, id: Id) -> Option<&Character> {
        self.index_of(id).map(|index| &self.actors[index].character)
    }

    pub fn position(&self, id: Id) -> Option<(f32, f32)> {
        self.index_of(id).map(|index| self.actors[index].pos)
    }

    /// How wide a traveller stands at rest: how much room it takes in a line.
    pub fn width(&self, id: Id) -> Option<f32> {
        self.index_of(id).map(|index| self.actors[index].width())
    }

    /// How tall a traveller stands at rest: how much of anyone behind it it hides.
    pub fn height(&self, id: Id) -> Option<f32> {
        self.index_of(id).map(|index| self.actors[index].height())
    }

    pub fn ids(&self) -> Vec<Id> {
        self.actors.iter().map(|actor| actor.id).collect()
    }

    /// Raises a traveller off the ground by `lift` pixels as drawn: peeking over something.
    pub fn set_lift(&mut self, id: Id, lift: f32) {
        if let Some(index) = self.index_of(id) {
            self.actors[index].lift = lift;
        }
    }

    /// Puts a traveller in a sack for the sack race, the one with this band, or takes it out.
    pub fn sack(&mut self, id: Id, sack: Option<u8>) {
        if let Some(index) = self.index_of(id) {
            self.actors[index].sack(sack);
        }
    }

    /// Tips a traveller over on its side, or stands it up again.
    pub fn tip(&mut self, id: Id, tipped: bool) {
        if let Some(index) = self.index_of(id) {
            self.actors[index].tip(tipped);
        }
    }

    /// Someone else of the colony comes along partway, by the layout's way in, to `to`.
    pub fn join(&mut self, cast: &Cast, id: Id, to: (f32, f32), now: f32) {
        if self.index_of(id).is_some() {
            return;
        }
        let Some(member) = cast.member(id) else {
            return;
        };
        let start = if self.reduce_motion {
            to
        } else {
            let behind = self.actors.len() as f32;
            (
                self.layout.entrance.0 + self.layout.entrance_step.0 * behind,
                self.layout.entrance.1 + self.layout.entrance_step.1 * (behind % 2.0),
            )
        };
        let mut actor = Actor::new(member, start, to.0 > start.0, self.reduce_motion);
        actor.begin(now, [Step::Stride { to }]);
        self.actors.push(actor);
        self.reserved.push(id);
    }

    /// What a traveller looks like right now, on its own canvas: for a close-up.
    pub fn picture(&mut self, id: Id, now: f32) -> Option<Canvas> {
        let index = self.index_of(id)?;
        Some(self.actors[index].picture(now))
    }

    /// Puts a traveller somewhere at once, without walking there.
    pub fn teleport(&mut self, id: Id, to: (f32, f32)) {
        if let Some(index) = self.index_of(id) {
            self.actors[index].pos = to;
        }
    }

    /// Shakes a prop for a moment, as when someone looks behind it.
    pub fn rustle(&mut self, prop: usize, now: f32) {
        if let Some(prop) = self.props.get_mut(prop) {
            prop.rustled = now;
        }
    }

    /// A named spot, with room for several: the `slot`th to arrive stands a little to one side
    /// of the one before.
    pub fn spot(&self, place: &str, slot: usize) -> (f32, f32) {
        let (x, y) = self
            .layout
            .spots
            .iter()
            .find(|(name, _)| *name == place)
            .or_else(|| self.layout.spots.iter().find(|(name, _)| *name == "centre"))
            .map_or_else(|| self.layout.nearest(192.0, 150.0), |(_, at)| *at);
        const SPREAD: [f32; 7] = [0.0, -22.0, 22.0, -44.0, 44.0, -66.0, 66.0];
        let (left, top, right, bottom) = self.layout.ground;
        let spot = (
            (x + SPREAD[slot % SPREAD.len()]).clamp(left, right),
            (y + (slot / SPREAD.len()) as f32 * 10.0 + (slot % 2) as f32 * 3.0).clamp(top, bottom),
        );
        self.layout.nearest(spot.0, spot.1)
    }

    /// Where `mover` would stand beside `target`.
    pub fn beside_of(&self, mover: Id, target: Id) -> (f32, f32) {
        match self.index_of(mover) {
            Some(index) => self.beside(index, target),
            None => self.spot("centre", 0),
        }
    }

    /// Where the pointer is, in scene pixels, for whoever looks up at it.
    pub fn set_pointer(&mut self, pointer: Option<(f32, f32)>) {
        self.pointer = pointer;
    }

    pub fn tick(&mut self, cast: &Cast, now: f32) {
        let dt = (now - self.clock).clamp(0.0, 0.1);
        self.clock = now;
        let everyone: Vec<Whereabouts> = self
            .actors
            .iter()
            .map(|actor| Whereabouts {
                id: actor.id,
                pos: actor.pos,
                walking: actor.walking(),
            })
            .collect();
        for actor in &mut self.actors {
            actor.advance(now, dt, &everyone);
        }
        for index in 0..self.actors.len() {
            if self.actors[index].is_idle() && !self.reserved.contains(&self.actors[index].id) {
                self.plan(index, cast, now);
            }
        }
        self.step_aside(now);
        self.look_at_the_pointer();
        // Whoever was being groomed and hasn't been stroked for a moment gets on with its day;
        // how far it got is kept, so brushing again carries on.
        let mut done = Vec::new();
        for (id, grooming) in &mut self.brushing {
            if grooming.held && grooming.progress < 1.0 && now - grooming.last > BRUSH_PATIENCE {
                grooming.held = false;
                done.push(*id);
            }
        }
        for id in done {
            if let Some(index) = self.index_of(id) {
                self.actors[index].begin(now, []);
            }
        }
    }

    /// Strokes a traveller with the brush, by `stroke` pixels of brush across it. It keeps still
    /// for it, answers in its own way as the grooming gets under way, halfway, and done, and the
    /// person's kindness counts as any other. Says what point it has just reached, if any.
    pub fn brush(&mut self, id: Id, stroke: f32, trust: &mut Trust, now: f32) -> Option<Brushing> {
        let index = self.index_of(id)?;
        let grooming = self.brushing.entry(id).or_insert(Grooming {
            progress: 0.0,
            last: now,
            held: false,
        });
        let before = grooming.progress;
        if before >= 1.0 {
            return None;
        }
        let after = (before + stroke / GROOMING).min(1.0);
        // Begun again whenever it isn't already keeping still for it.
        let begun = !grooming.held;
        *grooming = Grooming {
            progress: after,
            last: now,
            held: after < 1.0,
        };
        let reached = if after >= 1.0 {
            Some(Brushing::Done)
        } else if before < 0.5 && after >= 0.5 {
            Some(Brushing::Halfway)
        } else if begun {
            Some(Brushing::Begun)
        } else {
            None
        };
        if let Some(stage) = reached {
            let warmed = trust.warmed.get(&id).copied().unwrap_or(0.0);
            let beats = self.actors[index].character.brushed(stage, warmed);
            self.actors[index].begin(now, beats.into_iter().map(Step::Beat));
            if stage == Brushing::Done {
                trust
                    .warmed
                    .insert(id, (warmed + TRUST_STEP * 2.0).min(MAX_TRUST));
            }
        }
        reached
    }

    /// What everyone is wearing from the dress-up box, and who has been groomed till they
    /// shine: for the visit, carried from place to place.
    pub fn dress(&mut self, costumes: &HashMap<Id, &'static str>, groomed: &HashSet<Id>) {
        for actor in &mut self.actors {
            actor.wear(costumes.get(&actor.id).copied());
            actor.shine(groomed.contains(&actor.id));
        }
    }

    /// Who carries which prize won at hoopla, for the visit: everyone else carries nothing.
    pub fn carry(&mut self, carried: &[(Id, crate::fairground::prizes::Prize)]) {
        for actor in &mut self.actors {
            let prize = carried
                .iter()
                .find(|(carrier, _)| *carrier == actor.id)
                .map(|(_, prize)| *prize);
            actor.carry(prize);
        }
    }

    /// Holds something out to a traveller, who answers in its own way and as far as it has come
    /// to trust the person.
    pub fn offer(&mut self, id: Id, offer: Offer, trust: &mut Trust, now: f32) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let in_a_row = match trust.streak {
            Some((last, last_offer, count)) if last == id && last_offer == offer => count + 1,
            _ => 0,
        };
        trust.streak = Some((id, offer, in_a_row));
        let warmed = trust.warmed.get(&id).copied().unwrap_or(0.0);
        let beats = self.actors[index]
            .character
            .react(offer, warmed, in_a_row, &mut self.dice);
        trust
            .warmed
            .insert(id, (warmed + TRUST_STEP).min(MAX_TRUST));
        let turn = self.pointer.map(|(x, _)| Step::FaceX(x));
        self.actors[index].begin(
            now,
            turn.into_iter().chain(beats.into_iter().map(Step::Beat)),
        );
    }

    /// The traveller drawn at a point in scene pixels, front-most first. Anyone behind a prop
    /// at that point is not there to be found by pointing.
    pub fn actor_at(&mut self, x: f32, y: f32, now: f32) -> Option<Id> {
        let inside = |(left, top, right, bottom): (i32, i32, i32, i32)| {
            x >= left as f32
                && x <= right as f32 + 1.0
                && y >= top as f32
                && y <= bottom as f32 + 1.0
        };
        let mut order = self.drawing_order();
        order.reverse();
        for index in order {
            let actor = &mut self.actors[index];
            if inside(actor.bounds(now)) {
                let behind = self
                    .props
                    .iter()
                    .any(|prop| prop.base > actor.pos.1 && inside(prop.bounds()));
                return (!behind).then_some(actor.id);
            }
        }
        None
    }

    /// Where a traveller is drawn, in scene pixels, inclusive: left, top, right and bottom.
    #[cfg(test)]
    pub fn bounds(&mut self, id: Id, now: f32) -> Option<(i32, i32, i32, i32)> {
        let index = self.index_of(id)?;
        Some(self.actors[index].bounds(now))
    }

    /// Every layer of the place that stays still, by name: what is painted once and then laid
    /// down every frame, for checking that it is painted the same as before.
    #[cfg(test)]
    pub fn layers(&self) -> Vec<(&'static str, Canvas)> {
        let mut fixtures = Canvas::new(self.backdrop.width(), self.backdrop.height());
        for fixture in &self.fixtures {
            blit(&mut fixtures, &fixture.sprite, fixture.at.0, fixture.at.1);
        }
        let mut foreground = Canvas::new(self.backdrop.width(), self.backdrop.height());
        let (front, at) = &self.foreground;
        blit(&mut foreground, front, at.0, at.1);
        let mut layers = vec![
            ("backdrop", self.backdrop.clone()),
            ("foreground", foreground),
            ("still", self.still.clone()),
            ("fixtures", fixtures),
        ];
        if let Some(nightlights) = &self.nightlights {
            layers.push(("lamps", nightlights.lamps.clone()));
            layers.push(("sky", nightlights.sky.clone()));
        }
        layers
    }

    /// The props standing here, for seeing who is behind what.
    #[cfg(test)]
    pub fn props(&self) -> &[Prop] {
        &self.props
    }

    /// Which way a traveller faces.
    #[cfg(test)]
    pub fn facing_right(&self, id: Id) -> Option<bool> {
        self.index_of(id)
            .map(|index| self.actors[index].facing_right)
    }

    /// Whether a traveller is lying on its side.
    #[cfg(test)]
    pub fn tipped(&self, id: Id) -> Option<bool> {
        self.index_of(id).map(|index| self.actors[index].tipped())
    }

    /// Where the middle of a traveller's face is drawn, as it stands at rest.
    #[cfg(test)]
    pub fn face(&self, id: Id) -> Option<(i32, i32)> {
        self.index_of(id).map(|index| self.actors[index].face_at())
    }

    /// The top middle of a traveller as drawn, for a name tag over its head.
    pub fn head(&mut self, id: Id, now: f32) -> Option<(f32, f32)> {
        let index = self.index_of(id)?;
        let (left, top, right, _) = self.actors[index].bounds(now);
        Some(((left + right + 1) as f32 / 2.0, top as f32))
    }

    pub fn compose(&mut self, now: f32) -> Canvas {
        let mut scene = self.backdrop.clone();
        let order = self.drawing_order();
        for &index in &order {
            self.actors[index].draw_shadow(&mut scene, now);
        }
        // Travellers, props and anything flying about or set out together, back to front.
        let set_out: Vec<&Prop> = self.fliers.iter().chain(&self.fixtures).collect();
        let mut layers: Vec<(f32, Option<usize>, Option<usize>)> = order
            .iter()
            .map(|&index| (self.actors[index].pos.1, Some(index), None))
            .chain(
                self.props
                    .iter()
                    .enumerate()
                    .map(|(index, prop)| (prop.base, None, Some(index))),
            )
            .chain(
                set_out
                    .iter()
                    .enumerate()
                    .map(|(index, flier)| (flier.base, None, Some(self.props.len() + index))),
            )
            .collect();
        layers.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, actor, prop) in layers {
            if let Some(index) = prop.and_then(|index| index.checked_sub(self.props.len())) {
                let flier = set_out[index];
                blit(&mut scene, &flier.sprite, flier.at.0, flier.at.1);
                continue;
            }
            if let Some(index) = actor {
                self.actors[index].draw(&mut scene, now);
            }
            if let Some(index) = prop {
                let prop = &self.props[index];
                let nudge = nudge(prop, now, self.reduce_motion).unwrap_or(0);
                blit(&mut scene, &prop.sprite, prop.at.0 + nudge, prop.at.1);
            }
        }
        for &index in &order {
            let Some((cue, age)) = sign(self.speaker, &self.actors[index], now) else {
                continue;
            };
            let (left, top, right, _) = self.actors[index].bounds(now);
            draw_cue(
                &mut scene,
                cue,
                (left + right) / 2,
                top - 2,
                age,
                self.reduce_motion,
            );
        }
        let (front, at) = &self.foreground;
        blit(&mut scene, front, at.0, at.1);
        if let Some(nightlights) = &self.nightlights {
            if self.fixtures.is_empty() {
                nightlights.light(&mut scene, &self.still, self.daylight);
            } else {
                // What is set out is lit where it stands, as the place is.
                let still = self.still_set_out.get_or_insert_with(|| {
                    let mut still = self.still.clone();
                    for fixture in &self.fixtures {
                        blit(&mut still, &fixture.sprite, fixture.at.0, fixture.at.1);
                    }
                    still
                });
                nightlights.light(&mut scene, still, self.daylight);
            }
        }
        scene
    }

    /// What the place shows at `now`, as one number, for telling whether it needs composing
    /// again: everything set out in it, the hour's light, each prop as it shakes, and everyone
    /// in it as they look and stand, with any sign over their heads. `None` while a prize bobs
    /// as it is carried, when the place has to be composed every time.
    pub fn frame_key(&self, now: f32) -> Option<u64> {
        let mut hash = std::hash::DefaultHasher::new();
        (self.version, self.daylight.hour().to_bits()).hash(&mut hash);
        for (index, prop) in self.props.iter().enumerate() {
            if let Some(nudge) = nudge(prop, now, self.reduce_motion) {
                (index, nudge).hash(&mut hash);
            }
        }
        for index in self.drawing_order() {
            let actor = &self.actors[index];
            let sign = sign(self.speaker, actor, now)
                .map(|(cue, age)| Look::of(cue, age, self.reduce_motion));
            (index, actor.look(now)?, sign).hash(&mut hash);
        }
        Some(hash.finish())
    }

    /// When what the place shows next changes after `now`, if nothing else happens to it: the
    /// soonest anyone in it moves on a frame, blinks or finishes what it is doing, a prop stops
    /// shaking, or someone groomed gets on with its day. `now` while anyone is walking, about to
    /// start on something, a sign moves over anyone, or a prop is shaking; `None` when nothing
    /// will change of itself, as with motion reduced and everyone settled.
    pub fn next_change(&self, now: f32) -> Option<f32> {
        let actors = self.actors.iter().map(|actor| {
            if actor.is_idle() && !self.reserved.contains(&actor.id) {
                now
            } else {
                actor.next_change(now)
            }
        });
        let shaking = self
            .props
            .iter()
            .filter(|prop| nudge(prop, now, self.reduce_motion).is_some())
            .map(|_| now);
        let groomed = self
            .brushing
            .values()
            .filter(|grooming| grooming.held && grooming.progress < 1.0)
            .map(|grooming| grooming.last + BRUSH_PATIENCE);
        let speaking = self
            .speaker
            .filter(|id| self.index_of(*id).is_some() && !self.reduce_motion)
            .map(|_| now);
        actors
            .chain(shaking)
            .chain(groomed)
            .chain(speaking)
            .filter(|at| at.is_finite())
            .min_by(f32::total_cmp)
    }

    /// The beat an actor is playing now, for a test that checks what is shown.
    #[cfg(test)]
    pub fn beat_of(&self, id: Id) -> Option<crate::character::Beat> {
        self.index_of(id)
            .and_then(|index| self.actors[index].current_beat().copied())
    }

    fn index_of(&self, id: Id) -> Option<usize> {
        self.actors.iter().position(|actor| actor.id == id)
    }

    /// Back to front: whoever stands further up the ground is further away.
    fn drawing_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.actors.len()).collect();
        order.sort_by(|&a, &b| self.actors[a].pos.1.total_cmp(&self.actors[b].pos.1));
        order
    }

    /// Gives an idle traveller something to do, and anyone it is doing it with.
    fn plan(&mut self, index: usize, cast: &Cast, now: f32) {
        let id = self.actors[index].id;
        let free: Vec<Id> = self
            .actors
            .iter()
            .filter(|actor| actor.id != id && actor.is_free() && !self.reserved.contains(&actor.id))
            .map(|actor| actor.id)
            .collect();
        let parent = self.actors[index]
            .character
            .parent
            .filter(|parent| self.index_of(*parent).is_some() && !self.reserved.contains(parent));
        let company = Company {
            friend: cast.closest_friend(id, free.iter().copied()),
            playmate: cast.playmate(id, free.iter().copied()),
            parent,
        };
        let mut idea = self.actors[index].character.idea(company, &mut self.dice);
        // Sometimes a wander ends at something worth a look. With motion reduced the way there is
        // a cut, so nobody is kept from what stands on the Hilltop.
        if idea == Idea::Wander
            && !self.attractions.is_empty()
            && self.dice.chance(ATTRACTED)
            && let Some(&attraction) = self.dice.choose(&self.attractions)
        {
            let beats = self.actors[index]
                .character
                .enjoy(attraction.use_, &mut self.dice);
            let stand = self.layout.nearest(attraction.stand.0, attraction.stand.1);
            let steps = [
                Step::Walk {
                    to: self.make_room(index, stand),
                },
                Step::FaceX(attraction.facing_x),
            ]
            .into_iter()
            .chain(beats.into_iter().map(Step::Beat));
            self.actors[index].begin(now, steps);
            return;
        }
        if self.reduce_motion {
            // Otherwise a tableau rather than a stroll: everything happens where each one stands.
            idea = match idea {
                Idea::Wander | Idea::Visit(_) | Idea::PlayWith(_) | Idea::FollowParent(_) => {
                    Idea::Rest
                }
                other => other,
            };
        }
        let beats = self.actors[index].character.beats_for(idea, &mut self.dice);
        let mut steps = match idea {
            Idea::Wander => vec![Step::Walk {
                to: self.open_spot(index, cast, Ground::Anywhere),
            }],
            Idea::Sit if self.layout.seats.is_some() && self.dice.chance(0.6) => vec![Step::Walk {
                to: self.open_spot(index, cast, Ground::Seats),
            }],
            Idea::Nap if self.layout.shade.is_some() => vec![Step::Walk {
                to: self.open_spot(index, cast, Ground::Shade),
            }],
            Idea::Visit(other) | Idea::PlayWith(other) | Idea::FollowParent(other) => vec![
                Step::Walk {
                    to: self.make_room(index, self.beside(index, other)),
                },
                Step::Face(other),
            ],
            _ => Vec::new(),
        };
        if self.reduce_motion {
            steps.retain(|step| !matches!(step, Step::Walk { .. } | Step::Stride { .. }));
        }
        steps.extend(beats.into_iter().map(Step::Beat));
        self.actors[index].begin(now, steps);

        // The friend or playmate stops what it was idling at and joins in.
        if let Idea::Visit(other) | Idea::PlayWith(other) = idea
            && let Some(partner) = self.index_of(other)
        {
            let character = &self.actors[partner].character;
            let joined = match idea {
                Idea::PlayWith(_) => character.play_together(),
                _ => character.beats_for(Idea::Visit(id), &mut self.dice),
            };
            let steps = [Step::Await(id), Step::Face(id)]
                .into_iter()
                .chain(joined.into_iter().map(Step::Beat));
            self.actors[partner].begin(now, steps);
        }
    }

    /// Whether `index` standing at `spot` would be drawn over `other`, where it stands or where
    /// it is headed: closer than about half their widths side to side, and not far enough in
    /// front or behind to be clear of each other.
    fn crowds(&self, index: usize, spot: (f32, f32), other: usize) -> bool {
        let (me, them) = (&self.actors[index], &self.actors[other]);
        let there = them.destination();
        (spot.0 - there.0).abs() < (me.width() + them.width()) / 4.0 + 4.0
            && (spot.1 - there.1).abs() < CROWDED_DEPTH
    }

    /// `to`, or the nearest ground beside it nobody else stands on or is headed for, so no two
    /// stand over each other: at a find on the Hilltop, a third goes and stands beside the two
    /// already looking.
    fn make_room(&self, index: usize, to: (f32, f32)) -> (f32, f32) {
        let clear = |spot: (f32, f32)| {
            (0..self.actors.len())
                .filter(|other| *other != index)
                .all(|other| !self.crowds(index, spot, other))
        };
        if clear(to) {
            return to;
        }
        let step = self.actors[index].width() * 0.75 + 4.0;
        (1..=4)
            .flat_map(|ring| [1.0, -1.0].map(|side| side * step * ring as f32))
            .map(|offset| self.beside_point(to, offset))
            .find(|spot| clear(*spot))
            .unwrap_or(to)
    }

    /// Anyone free who has ended up standing over someone else, because a story or a game sent
    /// that one there, or they arrived together, steps aside. Of two free ones, the later in the
    /// colony moves, so they don't both.
    fn step_aside(&mut self, now: f32) {
        for index in 0..self.actors.len() {
            let me = &self.actors[index];
            if me.walking() || !me.is_free() || self.reserved.contains(&me.id) {
                continue;
            }
            let crowded = (0..self.actors.len()).any(|other| {
                let them = &self.actors[other];
                other != index
                    && !them.walking()
                    && (other < index || !them.is_free() || self.reserved.contains(&them.id))
                    && self.crowds(index, me.pos, other)
            });
            if !crowded {
                continue;
            }
            let to = self.make_room(index, me.pos);
            if to != me.pos {
                self.actors[index].begin(now, [Step::Walk { to }]);
            }
        }
    }

    /// A spot beside another traveller, on the side this one is coming from.
    fn beside(&self, index: usize, other: Id) -> (f32, f32) {
        let me = self.actors[index].pos;
        let Some(target) = self.index_of(other).map(|o| self.actors[o].destination()) else {
            return me;
        };
        let side = if me.0 < target.0 { -1.0 } else { 1.0 };
        self.beside_point((target.0, target.1 + 2.0), side * BESIDE)
    }

    /// Where to stand `offset` to one side of `at`: that side if there is ground there, the other
    /// if not, and failing both the nearest ground to it.
    pub fn beside_point(&self, at: (f32, f32), offset: f32) -> (f32, f32) {
        let (_, top, _, bottom) = self.layout.ground;
        let y = at.1.clamp(top, bottom);
        let mut x = at.0 + offset;
        if !(self.layout.walkable)(x, y) {
            x = at.0 - offset;
        }
        self.layout.nearest(x, y)
    }

    /// Somewhere on `ground` with room to stand: away from everyone else, well away from anyone
    /// this one is at odds with, and not too far to go.
    fn open_spot(&mut self, index: usize, cast: &Cast, ground: Ground) -> (f32, f32) {
        let (left, top, right, bottom) = match ground {
            Ground::Anywhere => self.layout.ground,
            Ground::Seats => self.layout.seats.unwrap_or(self.layout.ground),
            Ground::Shade => self.layout.shade.unwrap_or(self.layout.ground),
        };
        let me = &self.actors[index];
        let (id, here) = (me.id, me.pos);
        let mut best = (f32::MIN, self.layout.nearest(here.0, here.1));
        for _ in 0..14 {
            let spot = (self.dice.range(left, right), self.dice.range(top, bottom));
            if !(self.layout.walkable)(spot.0, spot.1) {
                continue;
            }
            let mut score = -distance(spot, here) * 0.15;
            let mut nearest = f32::MAX;
            for other in self.actors.iter().filter(|other| other.id != id) {
                let apart = distance(spot, other.destination());
                nearest = nearest.min(apart);
                if apart < 80.0 && cast.keeps_away(id, other.id) {
                    score -= 200.0;
                }
            }
            score += nearest.min(60.0);
            if score > best.0 {
                best = (score, spot);
            }
        }
        best.1
    }

    fn look_at_the_pointer(&mut self) {
        for actor in &mut self.actors {
            actor.gaze = match self.pointer {
                Some((x, y))
                    if (x - actor.pos.0).abs() < 90.0
                        && y < actor.pos.1 + 12.0
                        && y > actor.pos.1 - 90.0 =>
                {
                    let across = if x > actor.pos.0 + 6.0 {
                        1
                    } else if x < actor.pos.0 - 6.0 {
                        -1
                    } else {
                        0
                    };
                    let up = if y < actor.pos.1 - 48.0 {
                        -1
                    } else if y > actor.pos.1 - 6.0 {
                        1
                    } else {
                        0
                    };
                    GazeDirection::new(across, up)
                }
                _ => GazeDirection::default(),
            };
        }
    }
}

/// The sign over an actor's head, if any, and how long it has been there: its beat's own, or a
/// speech bubble over whoever is `speaking`, there as long as the line is.
fn sign(speaking: Option<Id>, actor: &Actor, now: f32) -> Option<(Cue, f32)> {
    let speaking = speaking == Some(actor.id);
    let cue = actor
        .current_beat()
        .and_then(|beat| beat.cue)
        .or(speaking.then_some(Cue::Speech))?;
    let age = if speaking {
        now
    } else {
        actor.step_elapsed(now)
    };
    Some((cue, age))
}

/// Whether two sets of things set out are the same, each where it was and as it looked.
fn same_props(a: &[Prop], b: &[Prop]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.at == b.at && a.base == b.base && a.sprite == b.sprite)
}

/// How far a prop is shaken aside at `now`, while it is shaking, as when someone looks behind
/// it.
fn nudge(prop: &Prop, now: f32, reduce_motion: bool) -> Option<i32> {
    let shaking = now - prop.rustled < RUSTLE_SECS && !reduce_motion;
    shaking.then(|| ((now * 40.0) as i32 % 2) * 2 - 1)
}

pub fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brushing_grooms_a_companion_in_stages_and_it_waits_for_more_if_left_off() {
        let cast = Cast::new(formiga_travel::sample::snapshot()).unwrap();
        let mut green = crate::green::open(&cast, 0.0);
        let id = cast.members[0].id;
        let mut trust = Trust::default();
        let mut now = 0.0;
        let mut reached = Vec::new();
        // Half the grooming, then a pause long enough for it to wander off.
        for _ in 0..20 {
            now += 0.1;
            reached.extend(green.brush(id, GROOMING / 40.0, &mut trust, now));
        }
        assert_eq!(reached, vec![Brushing::Begun, Brushing::Halfway]);
        green.tick(&cast, now + BRUSH_PATIENCE + 0.5);
        now += BRUSH_PATIENCE + 0.6;
        // Picked up again where it left off, and finished.
        reached.clear();
        for _ in 0..30 {
            now += 0.1;
            reached.extend(green.brush(id, GROOMING / 40.0, &mut trust, now));
        }
        assert_eq!(reached, vec![Brushing::Begun, Brushing::Done]);
        assert!(trust.warmed[&id] > 0.0);
        assert_eq!(
            green.brush(id, 50.0, &mut trust, now + 0.1),
            None,
            "already groomed"
        );
    }
    use crate::cast::sample;
    use crate::green;
    use crate::station::{SCENE_HEIGHT, SCENE_WIDTH};
    use formiga_art::BodyClip;
    use formiga_core::{ActionKind, Gesture};

    /// Runs a playground from `from` to `to` seconds, thirty ticks a second.
    pub fn run(playground: &mut Playground, cast: &Cast, from: f32, to: f32) {
        let mut now = from;
        while now < to {
            now += 1.0 / 30.0;
            playground.tick(cast, now);
        }
    }

    fn on_the_ground(playground: &Playground) -> bool {
        playground.actors.iter().all(|actor| {
            let (x, y) = actor.pos;
            [(0.0, 0.0), (0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5)]
                .iter()
                .any(|(dx, dy)| (playground.layout.walkable)(x + dx, y + dy))
        })
    }

    #[test]
    fn nobody_stands_over_anyone_else_at_a_find_a_friend_or_anywhere() {
        let cast = sample();
        // Finds spread over the summit, and a picnic table and a bandstand to gather round.
        let arrangement: crate::hilltop::Arrangement = [
            (0, "weathervane"),
            (2, "brass_lens"),
            (4, "sun_coin"),
            (13, "wooden_duck"),
            (1, "bandstand"),
            (8, "picnic_table"),
        ]
        .into_iter()
        .map(|(spot, id)| (spot, crate::hilltop::Standing::from(id)))
        .collect();
        let mut hilltop = crate::hilltop::open(&cast, 0.0, &arrangement);
        hilltop.set_attractions(crate::hilltop::attractions(&arrangement));
        let (fairground, _) = crate::fairground::open(&cast, 0.0);
        for (name, mut ground) in [
            ("the Hilltop", hilltop),
            ("the green", green::open(&cast, 0.0)),
            ("the Fairground", fairground),
        ] {
            let ids = ground.ids();
            let mut now = 0.0;
            for tick in 1..=30 * 180 {
                now += 1.0 / 30.0;
                ground.tick(&cast, now);
                if tick % 15 != 0 || now < 15.0 {
                    continue;
                }
                for (index, a) in ids.iter().enumerate() {
                    for b in &ids[index + 1..] {
                        if ground.walking(*a) || ground.walking(*b) {
                            continue;
                        }
                        let (at, bt) = (ground.position(*a).unwrap(), ground.position(*b).unwrap());
                        assert!(
                            (at.0 - bt.0).abs() >= 12.0 || (at.1 - bt.1).abs() >= CROWDED_DEPTH,
                            "in {name}, {now:.1} seconds in, two stand at {at:?} and {bt:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_colony_walks_in_and_then_keeps_to_the_ground() {
        let cast = sample();
        let mut green = green::open(&cast, 0.0);
        assert!(
            green
                .actors
                .iter()
                .all(|actor| actor.pos.0 > SCENE_WIDTH as f32)
        );
        run(&mut green, &cast, 0.0, 20.0);
        assert!(on_the_ground(&green));
        for second in 20..90 {
            run(&mut green, &cast, second as f32, second as f32 + 1.0);
            assert!(on_the_ground(&green), "someone strayed by {second}s");
        }
    }

    #[test]
    fn free_play_keeps_everyone_busy_with_something() {
        let cast = sample();
        let mut green = green::open(&cast, 0.0);
        let start: Vec<_> = green.actors.iter().map(|actor| actor.pos).collect();
        run(&mut green, &cast, 0.0, 60.0);
        let moved = green
            .actors
            .iter()
            .zip(&start)
            .filter(|(actor, start)| distance(actor.pos, **start) > 1.0)
            .count();
        assert_eq!(moved, green.actors.len());
    }

    #[test]
    fn a_pat_is_answered_at_once() {
        let cast = sample();
        let mut green = green::open(&cast, 0.0);
        run(&mut green, &cast, 0.0, 12.0);
        let id = green.actors[0].id;
        green.set_pointer(Some((10.0, 150.0)));
        green.offer(id, Offer::Pet, &mut Trust::default(), 12.0);
        green.tick(&cast, 12.05);
        let actor = &green.actors[0];
        assert!(!actor.facing_right, "it turned to the hand");
        let clip = actor.current_beat().map(|beat| beat.clip);
        assert!(
            matches!(
                clip,
                Some(BodyClip::Action(ActionKind::PetReaction))
                    | Some(BodyClip::Gesture(Gesture::Gasp | Gesture::Huff))
            ),
            "answered with {clip:?}"
        );
    }

    #[test]
    fn being_kind_builds_trust_but_only_so_far() {
        let cast = sample();
        let mut green = green::open(&cast, 0.0);
        let mut trust = Trust::default();
        let id = green.actors[1].id;
        for pat in 0..10 {
            green.offer(id, Offer::Snack, &mut trust, pat as f32);
        }
        assert_eq!(trust.warmed[&id], MAX_TRUST);
    }

    #[test]
    fn trust_won_on_the_green_is_still_there_at_the_fairground() {
        let cast = sample();
        let mut trust = Trust::default();
        let mut green = green::open(&cast, 0.0);
        let id = green.actors[1].id;
        for pat in 0..3 {
            green.offer(id, Offer::Pet, &mut trust, pat as f32);
        }
        let (mut fairground, _) = crate::fairground::open(&cast, 3.0);
        fairground.offer(id, Offer::Pet, &mut trust, 3.0);
        assert_eq!(trust.warmed[&id], (4.0 * TRUST_STEP).min(MAX_TRUST));
        assert_eq!(
            trust.streak,
            Some((id, Offer::Pet, 3)),
            "the same pat, a fourth time"
        );
    }

    #[test]
    fn with_reduced_motion_nobody_strolls() {
        let mut snapshot = formiga_travel::sample::snapshot();
        snapshot.presentation.reduce_motion = true;
        let cast = Cast::new(snapshot).unwrap();
        let mut green = green::open(&cast, 0.0);
        let start: Vec<_> = green.actors.iter().map(|actor| actor.pos).collect();
        run(&mut green, &cast, 0.0, 40.0);
        let now: Vec<_> = green.actors.iter().map(|actor| actor.pos).collect();
        assert_eq!(start, now);
    }

    #[test]
    fn with_reduced_motion_what_stands_on_the_hilltop_is_still_enjoyed() {
        let mut snapshot = formiga_travel::sample::snapshot();
        snapshot.presentation.reduce_motion = true;
        let cast = Cast::new(snapshot).unwrap();
        let mut green = green::open(&cast, 0.0);
        let stand = green.layout.nearest(200.0, 170.0);
        green.set_attractions(vec![Attraction {
            stand,
            facing_x: stand.0 + 12.0,
            use_: Use::Look,
        }]);
        run(&mut green, &cast, 0.0, 120.0);
        assert!(
            green.actors.iter().any(|actor| actor.pos == stand),
            "nobody went to have a look"
        );
    }

    #[test]
    fn hit_testing_finds_whoever_is_under_the_pointer() {
        let cast = sample();
        let mut green = green::open(&cast, 0.0);
        run(&mut green, &cast, 0.0, 15.0);
        let id = green.actors[2].id;
        let (x, y) = green.head(id, 15.0).unwrap();
        assert_eq!(green.actor_at(x, y + 6.0, 15.0), Some(id));
        assert_eq!(green.actor_at(2.0, 2.0, 15.0), None);
    }

    #[test]
    fn someone_behind_a_prop_is_hidden_by_it() {
        let cast = sample();
        let mut sprite = Canvas::new(60, 60);
        sprite.fill_rect(0, 0, 60, 60, formiga_art::Rgba::new(120, 80, 40, 255));
        let props = vec![Prop::new(sprite, (170, 100), 162.0)];
        let mut playground = Playground::new(
            &cast,
            0.0,
            green::layout(),
            Canvas::new(SCENE_WIDTH, SCENE_HEIGHT),
            Canvas::new(SCENE_WIDTH, SCENE_HEIGHT),
            props,
        );
        let id = playground.ids()[0];
        playground.reserve(vec![id]);
        playground.direct(id, vec![], 0.0);
        let index = playground.index_of(id).unwrap();
        playground.actors[index].pos = (200.0, 150.0);
        assert_eq!(playground.actor_at(200.0, 140.0, 0.0), None);
        let scene = playground.compose(0.0);
        assert_eq!(
            scene.get(200, 140),
            formiga_art::Rgba::new(120, 80, 40, 255)
        );
    }

    /// Plays the green on for `seconds` at sixty frames a second once everyone has settled in,
    /// in the light of dusk, and says at each frame what time it was, what the place showed by
    /// its key, when it said it would next change, and the picture composed.
    fn played(seconds: f32, reduce_motion: bool) -> Vec<(f32, Option<u64>, Option<f32>, Canvas)> {
        let mut cast = Cast::new(formiga_travel::sample::snapshot()).unwrap();
        cast.snapshot.presentation.reduce_motion = reduce_motion;
        let mut green = crate::green::open(&cast, 0.0);
        green.set_daylight(Daylight::at_hour(20.5));
        // Settled in first: the walk in from the lane is every frame anyway.
        run(&mut green, &cast, 0.0, 20.0);
        (0..(seconds * 60.0) as usize)
            .map(|frame| {
                let now = 20.0 + frame as f32 / 60.0;
                green.tick(&cast, now);
                let key = green.frame_key(now);
                let next = green.next_change(now);
                (now, key, next, green.compose(now))
            })
            .collect()
    }

    #[test]
    fn a_frame_showing_the_same_has_the_same_key_and_every_change_is_foreseen() {
        for reduce_motion in [false, true] {
            let frames = played(30.0, reduce_motion);
            let mut keyed = 0;
            for pair in frames.windows(2) {
                let ((_, was, next, before), (now, key, _, after)) = (&pair[0], &pair[1]);
                if key.is_some() && key == was {
                    keyed += 1;
                    assert!(
                        before == after,
                        "the same key, but not the same picture at {now}"
                    );
                }
                // Nothing changes of itself before the place said it would.
                if next.is_none_or(|next| *now < next) {
                    assert_eq!(key, was, "changed at {now} before {next:?}");
                }
            }
            // A green in full swing has someone walking or dozing nearly every frame; with
            // motion reduced, it is still nearly all the time.
            assert!(
                !reduce_motion || keyed > frames.len() * 9 / 10,
                "hardly a frame was the same: {keyed}"
            );
        }
    }

    #[test]
    fn anything_that_changes_the_picture_changes_the_key() {
        let cast = Cast::new(formiga_travel::sample::snapshot()).unwrap();
        let mut green = crate::green::open(&cast, 0.0);
        run(&mut green, &cast, 0.0, 20.0);
        let now = 20.0;
        let id = cast.members[0].id;
        let key = |green: &Playground| green.frame_key(now).unwrap();
        let mut keys = vec![key(&green)];
        assert_eq!(green.frame_key(now), Some(keys[0]), "asked twice, the same");
        type Change = Box<dyn Fn(&mut Playground)>;
        let changes: Vec<Change> = vec![
            Box::new(|g| g.set_daylight(Daylight::at_hour(21.0))),
            Box::new(move |g| g.dress(&HashMap::from([(id, "wizard_hat")]), &HashSet::new())),
            Box::new(move |g| g.dress(&HashMap::new(), &HashSet::from([id]))),
            Box::new(move |g| g.sack(id, Some(1))),
            Box::new(move |g| g.tip(id, true)),
            Box::new(move |g| g.set_lift(id, 4.0)),
            Box::new(move |g| g.teleport(id, (120.0, 170.0))),
            Box::new(|g| g.set_props(Vec::new())),
            Box::new(|g| g.set_fliers(vec![Prop::new(Canvas::new(2, 2), (40, 40), 41.0)])),
            Box::new(|g| g.set_fixtures(vec![Prop::new(Canvas::new(3, 3), (60, 60), 61.0)])),
            Box::new(move |g| g.direct(id, vec![Step::FaceX(0.0)], now - 5.0)),
        ];
        for change in changes {
            change(&mut green);
            green.tick(&cast, now);
            let changed = key(&green);
            assert!(!keys.contains(&changed), "a change left the key as it was");
            keys.push(changed);
        }
        // Fliers set out again just as they were change nothing.
        green.set_fliers(vec![Prop::new(Canvas::new(2, 2), (40, 40), 41.0)]);
        assert_eq!(key(&green), *keys.last().unwrap());
        // A speech bubble over whoever is speaking, and its dots as they light.
        green.set_speaker(Some(id));
        let speaking = key(&green);
        assert!(
            !keys.contains(&speaking),
            "the speech bubble left the key as it was"
        );
        assert_ne!(
            green.frame_key(now + 0.34),
            Some(speaking),
            "the dots never lit"
        );
        // A prize carried bobs with the clock, so it is drawn afresh every time.
        green.carry(&[(id, crate::fairground::prizes::Prize::ALL[0])]);
        assert_eq!(green.frame_key(now), None);
    }
}
