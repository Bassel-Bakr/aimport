//! Says what is in a map, and finds the places of the player and the bots in it
//! (docs/kovaaks-sce-format.md, section 5).
//!
//! One unit is 1 cm if `MapScale` is 1, which scales everything in the map, but
//! no characters. A body appears above its spawn point by its own height.

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use geometry::maths::Maths;
use std::collections::BTreeMap;
use std::ops::Range;

use crate::common::step::Step;
use crate::common::teams::{Roster, Teams};
use crate::common::waypoints::{Path, Route};
use crate::file::profiles::Profiles;
use crate::map::colours::Colours;
use crate::map::labels::Label;
use crate::map::prepared::Name;
use crate::map::shells::Side;
use contracts::report::Report;
use contracts::scenario::map::{Area, Effect, Look, Map, Passage, Patch, Spawn, SpawnGroup, Zone};
use contracts::scenario::{Bots, Sourced};
use geometry::mesh::Placement;
use geometry::solid::{Solid, Surface};
use geometry::space::{Point, bounds};
use physics::obstacles::{Filling, Obstacles};
use support::settings::{Settings, shorten};

/// The map's section, as a report shows it.
const MAP_DATA: &str = "[Map Data]";

/// Reason for props that are not built.
const TOO_NEAR: &str = "props that only look good are left out at the player and where they are close in front of bots";

/// What is in a map, before anything is known about the characters.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Layout {
    /// Everything that stops something.
    pub(crate) solids: Vec<Solid>,
    /// Those of them that have another size in the game than conversions make them, as large as they are there, by the numbers of these solids: boxes
    /// that are thinner, and others that do not take over their scale.
    pub(crate) thin: BTreeMap<usize, Solid>,
    /// What is behind the sides of some of the solids, if it is not known to be the same as in most.
    pub(crate) fillings: Vec<(Range<usize>, Filling)>,
    /// How long the meshes of the parts of props are along each of their axes, by the numbers of their solids. All others are as long as they
    /// are wide and high.
    pub(crate) lengths: BTreeMap<usize, Point>,
    /// The flat sides of the brushes that have nothing behind them, each instead of some of the solids.
    pub(crate) shells: Vec<(Range<usize>, Vec<Side>)>,
    /// A number for each corner of the sides of a shell, by the number of its first solid, if the game does not join those at the same place.
    pub(crate) names: BTreeMap<usize, Vec<Vec<usize>>>,
    /// Where the mesh of a shell is in the map as the game builds it, by the number of its first solid. A unit of the mesh is 1 cm.
    pub(crate) origins: BTreeMap<usize, Placement>,
    /// How that is turned with the numbers of the game.
    pub(crate) turns: BTreeMap<usize, [f32; 4]>,
    /// The cut blocks of which no solid can be built, such as those whose corners are all at one place.
    pub(crate) flats: Vec<Flat>,
    /// The parts of each thing that only stops looks, such as thin props and water, with its place among everything that stops something.
    pub(crate) veils: Vec<(usize, Vec<Solid>)>,
    /// The places among everything that stops something of all blocks whose corners are no numbers along an axis, each with the box around it.
    pub(crate) voids: Vec<(usize, [Point; 2])>,
    /// How many solids come before each thing without one that stops something: a cut block or such a prop.
    pub(crate) extras: Vec<usize>,
    /// The meshes of the game that stand in the map, for whoever knows what the game has prepared of them.
    pub(crate) meshes: Vec<Mesh>,
    /// The solids of props and of cut blocks, which have the type `WorldStatic` in the game (0x1409d4820 and 0x142b54110). Whole blocks have
    /// `WorldDynamic` (0x142ba2cc0).
    pub(crate) statics: Vec<Range<usize>>,
    /// The parts of each prop that only looks good.
    pub(crate) props: Vec<Vec<Solid>>,
    /// Where characters can appear.
    pub(crate) places: Vec<Place>,
    /// The zones that do something to characters.
    pub(crate) zones: Vec<Zone>,
    /// All zones in the order of the map, with those that take no health away, because bots still feel these.
    pub(crate) objects: Vec<Zone>,
    /// The scale of each of them, before that of the map. It is below 0 on an axis that mirrors it.
    pub(crate) scales: Vec<Point>,
    /// How many things that stop something come before each of them.
    pub(crate) places_before: Vec<usize>,
    /// The height of the lowest corner of all blocks, if there are any (0x141110030).
    pub(crate) lowest: Option<f64>,
    /// What everybody sees instead of some of the solids.
    pub(crate) looks: Vec<Look>,
    /// The text labels.
    pub(crate) labels: Vec<Label>,
    /// The surfaces with a flat colour.
    pub(crate) colours: Colours,
    /// Names of the objects that are left out, with the reason and how many
    /// there are.
    pub(crate) left_out: BTreeMap<(String, &'static str), usize>,
    /// Ways in which the map may differ from what the file means.
    pub(crate) caveats: Vec<&'static str>,
}

/// A cut block without a solid. Its triangles stop something all the same.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flat {
    /// Its place among everything that stops something.
    pub(crate) place: usize,
    /// What it stops.
    pub(crate) surface: Surface,
    /// Its triangles.
    pub(crate) sides: Vec<Side>,
    /// A number for each of their corners. The game does not join those at the same place.
    pub(crate) names: Vec<Vec<usize>>,
    /// Where its mesh is, in the units of the game.
    pub(crate) at: Placement,
    /// How that is turned with the numbers of the game.
    pub(crate) turn: Option<[f32; 4]>,
}

/// A mesh of the game that stops something in a map.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mesh {
    /// Its name.
    pub(crate) name: Name,
    /// Where it is, in units of the map. A unit of the mesh is 1 cm.
    pub(crate) at: Placement,
    /// How it is turned with the numbers of the game, if these are known.
    pub(crate) turn: Option<[f32; 4]>,
    /// The solids that stand for it.
    pub(crate) solids: Range<usize>,
    /// The number of its parts among those that only stop looks, if it stops nothing else.
    pub(crate) veil: Option<usize>,
}

/// A place where characters can appear.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    /// The place itself.
    pub(crate) area: Area,
    /// The teams that use it.
    pub(crate) teams: Teams,
    /// Names of the characters that use it with commas between them, or nothing if all do.
    pub(crate) characters: String,
    /// The way along waypoints that bots from here follow if their movement patterns say so.
    pub(crate) path: Option<Path>,
    /// The same way as the game follows it.
    pub(crate) route: Route,
    /// Whether it is a volume, even one without a size.
    pub(crate) is_volume: bool,
    /// The size of its box as its file has it, which is below 0 along an axis that it mirrors.
    pub(crate) extent: Point,
}

/// What decides where a bot appears.
#[derive(Debug, PartialEq)]
struct Rule {
    /// Indices of its places.
    places: Vec<usize>,
    /// Where the bot appears next to a place.
    step: Step,
}

/// Tells whether a prop is at a place of the player, or close in front of places of bots.
fn is_in_the_way(prop: &[Solid], spawns: &[Spawn], bots: &[Point]) -> bool {
    prop.iter().any(|part| {
        let (low, high) = bounds(&part.bodies().concat());
        let mut eyes = spawns.iter().map(|spawn| spawn.position);
        eyes.any(|eyes| {
            let gap = gap(low, high, eyes);
            let half = (high - low).length() / 2.0;
            let is_large =
                half > KOVAAKS.map_read.prop_share * ((low + high) * 0.5 - eyes).length();
            let is_near = gap < KOVAAKS.map_read.prop_distance;
            gap < KOVAAKS.map_read.prop_gap
                || (is_near || is_large) && is_in_front(part, eyes, bots, is_near)
        })
    })
}

/// Returns the distance between a box along the axes and a point.
fn gap(low: Point, high: Point, point: Point) -> f64 {
    let sides = (low - point).axes().into_iter().zip((point - high).axes());
    let gaps = sides.map(|(below, above)| below.max(above).max(0.0));
    gaps.map(|gap| gap * gap).sum::<f64>().sqrt()
}

/// Tells whether no side of a body has both the player and the bots in front of it. Near the player, it
/// may not hide bots that are a little further to the sides either.
fn is_in_front(part: &Solid, eyes: Point, bots: &[Point], is_near: bool) -> bool {
    let body = Obstacles::new([part]);
    let hides = |way: Point| {
        let near = body.way(eyes, way.unit());
        near.is_some_and(|near| near < way.length())
    };
    let (sin, cos) = KOVAAKS.map_read.prop_angle.to_radians().sine_cosine();
    let mut turned = bots.iter().flat_map(|bot| {
        let way = *bot - eyes;
        [sin, -sin].map(|sin| {
            let side = way.x * sin + way.y * cos;
            Point::new(way.x * cos - way.y * sin, side, way.z)
        })
    });
    let places: Vec<_> = bots.iter().copied().chain([eyes]).collect();
    !body.is_behind(&places) || is_near && turned.any(hides)
}

/// Returns the middle and the corners of the places where bots appear.
fn bot_places(groups: &[SpawnGroup]) -> Vec<Point> {
    let areas = groups.iter().flat_map(|group| &group.areas);
    let places = areas.flat_map(|area| {
        let ends = [-0.5, 0.0, 0.5];
        let ends = ends.map(|x| ends.map(|y| ends.map(|z| Point::new(x, y, z))));
        let points = ends.into_iter().flatten().flatten();
        points.map(|end| area.position + area.turn.apply(end.scaled(area.size)))
    });
    places.collect()
}

/// Returns the scale of a map that is read. With a scale of 0, everything in it is in one point already (docs/porting-followup.md, C-107).
fn scale(top: &Settings) -> f64 {
    let scale = top.number("MapScale").unwrap_or(1.0);
    if scale == 0.0 { 1.0 } else { scale }
}

impl Layout {
    /// Notes how low a brush reaches whose blocks were added after the first ones. The game does not look for its lowest corner, but for that of
    /// the box around its shape, which is turned like the brush (0x141110030 and 0x1409cc7b0).
    pub(crate) fn sink(&mut self, first: usize) {
        let Some(block) = self.solids.get(first) else {
            return;
        };
        let blocks = (first..self.solids.len()).map(|index| self.real(index));
        let corners: Vec<_> = blocks.flat_map(Solid::bodies).flatten().collect();
        let ends = block.rotation.axes().map(|axis| {
            let heights = corners.iter().map(|corner| corner.dot(axis) * axis.z);
            heights.fold(f64::INFINITY, f64::min)
        });
        self.lowest = Some(ends.iter().sum())
            .into_iter()
            .chain(self.lowest)
            .reduce(f64::min);
    }

    /// Adds a zone that does something.
    pub(crate) fn add_zone(&mut self, zone: Zone) {
        self.add_object(zone.clone(), zone.size * KOVAAKS.file_json.length.recip());
        self.zones.push(zone);
    }

    /// Adds a zone that maybe does nothing, and notes how much of the map comes before it.
    pub(crate) fn add_object(&mut self, zone: Zone, scale: Point) {
        self.scales.push(scale);
        self.objects.push(zone);
        self.places_before
            .push(self.solids.len() + self.extras.len());
    }

    /// Returns the place of a solid among everything that stops something.
    pub(crate) fn place(&self, solid: usize) -> usize {
        solid
            + self
                .extras
                .iter()
                .take_while(|before| **before <= solid)
                .count()
    }

    /// Adds the parts of something that only stops looks.
    pub(crate) fn add_veil(&mut self, parts: Vec<Solid>) {
        let place = self.take_place();
        self.veils.push((place, parts));
    }

    /// Returns the next place there for something without a solid.
    pub(crate) fn take_place(&mut self) -> usize {
        let place = self.solids.len() + self.extras.len();
        self.extras.push(self.solids.len());
        place
    }

    /// Notes what is behind the sides of all solids that were added after the first ones.
    pub(crate) fn fill(&mut self, first: usize, filling: Filling) {
        self.fillings.push((first..self.solids.len(), filling));
    }

    /// Notes the flat sides that somebody meets instead of all solids that were added after the first ones.
    pub(crate) fn cover(&mut self, first: usize, sides: Vec<Side>) {
        self.shells.push((first..self.solids.len(), sides));
    }

    /// Tells whether somebody meets flat sides instead of a solid.
    pub(crate) fn is_covered(&self, index: usize) -> bool {
        self.shells
            .iter()
            .any(|(solids, _)| solids.contains(&index))
    }

    /// Returns a solid as thick as it is in the game.
    pub(crate) fn real(&self, index: usize) -> &Solid {
        self.thin.get(&index).unwrap_or(&self.solids[index])
    }

    /// Returns the first solid of the mesh to which a solid belongs, and what is behind the sides of that.
    pub(crate) fn mesh(&self, index: usize) -> (usize, Filling) {
        let mut fillings = self.fillings.iter();
        let own = fillings.find(|(solids, _)| solids.contains(&index));
        own.map_or((index, Filling::Full), |(solids, filling)| {
            (solids.start, *filling)
        })
    }

    /// Returns how long the mesh of a solid is along each of its axes, in any unit.
    pub(crate) fn lengths(&self, index: usize) -> Point {
        self.lengths
            .get(&index)
            .copied()
            .unwrap_or(Point::new(1.0, 1.0, 1.0))
    }

    /// Notes that an object is left out.
    pub(crate) fn leave_out(&mut self, name: &str, reason: &'static str) {
        *self.left_out.entry((shorten(name), reason)).or_default() += 1;
    }

    /// Adds a caveat that may be there already.
    pub(crate) fn add_caveat(&mut self, caveat: &'static str) {
        if !self.caveats.contains(&caveat) {
            self.caveats.push(caveat);
        }
    }

    /// Reports the objects that are left out, and notes the map for the writer.
    pub(crate) fn account_for_all(&self, report: &mut Report) {
        for ((name, reason), count) in &self.left_out {
            let source = format!("{MAP_DATA} {count} x {name}");
            report.add(&[source], None, &[reason]);
        }
        report.expect(vec![MAP_DATA.to_owned()]);
    }

    /// Returns the paths of all places of each spawn group of a scenario with these bots, in the order of the groups.
    pub(crate) fn paths(
        &self,
        top: &Settings,
        profiles: &Profiles,
        bots: &Bots,
    ) -> Vec<Vec<Option<Path>>> {
        let scale = scale(top);
        let (rules, _) = self.rules(top, profiles, bots);
        let scaled = |path: Path| Path {
            points: path.points.iter().map(|point| *point * scale).collect(),
            ..path
        };
        let path = |index: &usize| self.places[*index].path.clone().map(scaled);
        let paths = rules
            .iter()
            .map(|(rule, _)| rule.places.iter().map(path).collect());
        paths.collect()
    }

    /// Builds the map of a scenario with these bots.
    pub(crate) fn convert(&self, top: &Settings, profiles: &Profiles, bots: &Bots) -> Sourced<Map> {
        let scale = scale(top);
        let (rules, is_complete) = self.rules(top, profiles, bots);
        let groups = rules.into_iter().map(|(rule, bots)| SpawnGroup {
            areas: self.areas(&rule, scale),
            bots,
            path: None,
        });
        let groups: Vec<_> = groups.collect();
        let bots = bot_places(&groups);
        let player_spawns = self.player_spawns(top, profiles, scale);
        let mut solids: Vec<_> = self.solids.iter().map(|s| scaled(s, scale)).collect();
        let props = self.props.iter();
        let props = props.map(|prop| prop.iter().map(|s| scaled(s, scale)).collect::<Vec<_>>());
        let (near, far): (Vec<_>, Vec<_>) =
            props.partition(|it| is_in_the_way(it, &player_spawns, &bots));
        solids.extend(far.into_iter().flatten());
        let map = Map {
            spawn_groups: groups,
            solids,
            player_spawns,
            zones: self.zones.iter().map(|it| scaled_zone(it, scale)).collect(),
            looks: self.looks.iter().map(|it| scaled_look(it, scale)).collect(),
            exits: Vec::new(),
            movers: Vec::new(),
            doors: Vec::new(),
            ways: Vec::new(),
        };
        let mut map = top.sourced(map, &["MapScale", "PlayerTeam", "BotTeams"]);
        map.sources.insert(0, MAP_DATA.to_owned());
        map.caveats.extend(&self.caveats);
        map.caveats.extend((!near.is_empty()).then_some(TOO_NEAR));
        if !is_complete {
            map = map.caveat("some bots have no spawn point of their own, so they use others");
        }
        map
    }

    /// Returns where the player appears, with the places that no bot uses first.
    /// Without any, all places are possible.
    fn player_spawns(&self, top: &Settings, profiles: &Profiles, scale: f64) -> Vec<Spawn> {
        let team = Teams::of(top.text("PlayerTeam"));
        let name = top.text("PlayerProfile");
        let mut places = self.find(|place| team.may_use(place.teams) && place.is_for(name));
        if places.is_empty() {
            places = self.find(|_| true);
        }
        places.sort_by_key(|index| self.places[*index].teams != team);
        let step = Step::read(&profiles.character(name));
        let spawns = places.into_iter().map(|index| {
            let area = &self.places[index].area;
            Spawn {
                position: area.position * scale + step.to_body(),
                rotation: area.rotation.upright(),
            }
        });
        spawns.collect()
    }

    /// Finds where every bot appears, and tells whether each one has places of
    /// its own. Bots that appear at the same places are together.
    fn rules(
        &self,
        top: &Settings,
        profiles: &Profiles,
        bots: &Bots,
    ) -> (Vec<(Rule, Vec<String>)>, bool) {
        let mut rules: Vec<(Rule, Vec<String>)> = Vec::new();
        let mut is_complete = true;
        let mut count = 0;
        for kind in &bots.kinds {
            let bot = kind.profile.as_ref();
            let character = bot.map_or("", |bot| bot.value.character.name.as_str());
            let teams = bot_teams(top, profiles, &kind.name);
            let (places, is_own) = self.bot_places(top, teams, character);
            is_complete &= is_own;
            let rule = Rule {
                places,
                step: Step::read(&profiles.character(character)),
            };
            if let Some((_, bots)) = rules.iter_mut().find(|(other, _)| *other == rule) {
                bots.push(kind.name.clone());
                continue;
            }
            count += rule.places.len();
            if count > KOVAAKS.map_read.most_places {
                return (rules, false);
            }
            if !rule.places.is_empty() {
                rules.push((rule, vec![kind.name.clone()]));
            }
        }
        (rules, is_complete)
    }

    /// Finds the places of a bot, and tells whether they are its own. Others are
    /// those of other bots, or else those of the player. Bots without a team do
    /// not use the player's places.
    fn bot_places(&self, top: &Settings, teams: Teams, character: &str) -> (Vec<usize>, bool) {
        let player = Teams::of(top.text("PlayerTeam"));
        let is_players = |place: &Place| place.teams == player && player.0 != 0;
        let own = self.find(|place| {
            let is_open = teams.0 != 0 || !is_players(place);
            is_open && teams.may_use(place.teams) && place.is_for(character)
        });
        if !own.is_empty() || self.places.is_empty() {
            return (own, true);
        }
        let others = self.find(|place| !is_players(place));
        if others.is_empty() {
            (self.find(|_| true), false)
        } else {
            (others, false)
        }
    }

    /// Tells whether a character of these teams has a place of its own, or whether there are no places at all.
    pub(crate) fn has_place(&self, top: &Settings, teams: Teams, character: &str) -> bool {
        self.bot_places(top, teams, character).1
    }

    /// Returns the indices of some places.
    fn find(&self, is_wanted: impl Fn(&Place) -> bool) -> Vec<usize> {
        let places = self.places.iter().enumerate();
        let places = places.filter(|(_, place)| is_wanted(place));
        places.map(|(index, _)| index).collect()
    }

    /// Returns the places in which a bot appears. The random distance goes along the axes of the map
    /// wherever the spawn point looks (docs/porting-followup.md, C-018).
    fn areas(&self, rule: &Rule, scale: f64) -> Vec<Area> {
        let step = Area {
            size: rule.step.size,
            ..Area::default()
        };
        let areas = rule.places.iter().map(|index| {
            let area = self.places[*index].area;
            Area {
                position: area.position * scale + rule.step.to_body(),
                size: area.size * scale + step.size_along(area.turn),
                spread: step.size,
                step: rule.step.to_body(),
                ..area
            }
        });
        areas.collect()
    }
}

impl Place {
    /// Tells whether a character may appear here.
    pub(crate) fn is_for(&self, character: &str) -> bool {
        let mut names = self.characters.split(',').filter(|name| !name.is_empty());
        self.characters.is_empty() || names.any(|name| name.eq_ignore_ascii_case(character))
    }
}

/// Returns a solid with its place and size multiplied.
pub(crate) fn scaled(solid: &Solid, scale: f64) -> Solid {
    Solid {
        position: solid.position * scale,
        size: solid.size * scale,
        ..solid.clone()
    }
}

/// Returns a look with all its places multiplied.
fn scaled_look(look: &Look, scale: f64) -> Look {
    let parts = look.parts.iter().map(|part| Patch {
        colour: part.colour,
        triangles: part
            .triangles
            .iter()
            .map(|it| it.map(|corner| corner * scale))
            .collect(),
    });
    Look {
        solids: look.solids.clone(),
        parts: parts.collect(),
    }
}

/// Returns a zone with all its places and its size multiplied.
pub(crate) fn scaled_zone(zone: &Zone, scale: f64) -> Zone {
    Zone {
        position: zone.position * scale,
        size: zone.size * scale,
        effect: match zone.effect {
            Effect::Move(passage) => Effect::Move(Passage {
                place: passage.place * scale,
                ..passage
            }),
            Effect::Throw(peak) => Effect::Throw(peak * scale),
            other => other,
        },
        ..zone.clone()
    }
}

/// Returns the teams of a bot in all of its slots.
fn bot_teams(top: &Settings, profiles: &Profiles, name: &str) -> Teams {
    let roster = Roster::read(top, profiles);
    roster.teams(name).fold(Teams(0), Teams::with)
}
