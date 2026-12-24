//! Reads the map of a KovaaKs scenario, which is either a JSON object or a
//! Reflex map (docs/kovaaks-sce-format.md, section 5).
//!
//! One unit is 1 cm if `MapScale` is 1, which scales everything in the map, but
//! no characters. A body appears above its spawn point by its own height.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::common::rise::Rise;
use crate::file::format;
use crate::read::profiles::Profiles;
use crate::read::profiles::vector;
use contracts::model::Bots;
use contracts::model::Sourced;
use contracts::model::map::Area;
use contracts::model::map::Effect;
use contracts::model::map::Map;
use contracts::model::map::Passage;
use contracts::model::map::Spawn;
use contracts::model::map::SpawnGroup;
use contracts::model::map::Zone;
use contracts::report::Report;
use geometry::solid::Solid;
use geometry::space::Point;
use geometry::space::bounds;
use physics::obstacles::Obstacles;
use support::settings::Settings;
use support::settings::parse_number;
use support::settings::shorten;

/// The map's section, as a report shows it.
const MAP_DATA: &str = "[Map Data]";

/// Most places that the bots may have together. A file can repeat the same ones
/// for many bots.
const MOST_PLACES: usize = 200_000;

/// Reason for props that are not built.
const TOO_NEAR: &str = "props that only look good are left out at the player and where they are close in front of bots";

/// Gap in centimetres between the middle of the player and a prop that only looks good.
const PROP_GAP: f64 = 60.0;

/// Distance in centimetres from which a small prop may be in front of bots.
const PROP_DISTANCE: f64 = 500.0;

/// Largest size of such a small prop, as a share of its distance.
const PROP_SHARE: f64 = 0.5;

/// Angle in degrees by which bots may move to the side without getting behind what is near the player.
const PROP_ANGLE: f64 = 15.0;

/// What is in a map, before anything is known about the characters.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Layout {
    /// Everything that stops something.
    pub(crate) solids: Vec<Solid>,
    /// The parts of each prop that only looks good.
    pub(crate) props: Vec<Vec<Solid>>,
    /// Where characters can appear.
    pub(crate) places: Vec<Place>,
    /// The zones that do something to characters.
    pub(crate) zones: Vec<Zone>,
    /// Names of the objects that are left out, with the reason and how many
    /// there are.
    pub(crate) left_out: BTreeMap<(String, &'static str), usize>,
    /// Ways in which the map may differ from what the file means.
    pub(crate) caveats: Vec<&'static str>,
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
}

/// A way along waypoints.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Path {
    /// Where the waypoints are, in their order.
    pub points: Vec<Point>,
    /// Whether the bots go back to the first waypoint after the last one, again and again.
    pub looping: bool,
}

/// Some teams, with a bit for each one. The first team has the lowest bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Teams(pub(crate) u32);

impl Teams {
    /// Reads the number of a team, where 0 is no team.
    pub(crate) fn of(number: &str) -> Self {
        match parse_number(number).unwrap_or_default() as u32 {
            number @ 1..=32 => Self(1 << (number - 1)),
            _ => Self(0),
        }
    }

    /// Adds other teams.
    fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Tells whether one of the teams may use a place. Who has no team may use all, and nobody else uses
    /// those without a team (docs/porting-followup.md, C-082).
    fn may_use(self, place: &Place) -> bool {
        self.0 == 0 || place.teams.0 & self.0 != 0
    }
}

/// What decides where a bot appears.
#[derive(Debug, PartialEq)]
struct Rule {
    /// Indices of its places.
    places: Vec<usize>,
    /// Where the bot appears next to a place.
    step: Step,
}

/// Where a character appears next to its spawn point.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    /// Distance to the middle of a box.
    middle: Point,
    /// Size of the box, in which the character appears at random.
    size: Point,
    /// How far the middle of the body is above that.
    rise: f64,
}

impl Step {
    /// Reads the random distance, or the fixed one of older files if an end of it is missing.
    fn read(profile: &Settings) -> Self {
        let ends = ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| profile.get(key).map(vector));
        let fixed = ["SpawnXOffset", "SpawnYOffset", "VerticalSpawnOffset"];
        let fixed = Point::from(fixed.map(|key| profile.signed(key)));
        let [low, high] = match ends {
            [Some(low), Some(high)] => [low, high],
            _ => [fixed; 2],
        };
        Self {
            middle: (low + high) * 0.5,
            size: Point::from((high - low).axes().map(f64::abs)),
            rise: Rise::read(profile).body(),
        }
    }

    /// Returns the distance from the spawn point to the middle of the body.
    fn to_body(self) -> Point {
        self.middle + Point::new(0.0, 0.0, self.rise)
    }
}

/// Tells whether a prop is at a place of the player, or close in front of places of bots.
fn is_in_the_way(prop: &[Solid], spawns: &[Spawn], bots: &[Point]) -> bool {
    prop.iter().any(|part| {
        let (low, high) = bounds(&part.bodies().concat());
        let mut eyes = spawns.iter().map(|spawn| spawn.position);
        eyes.any(|eyes| {
            let gap = gap(low, high, eyes);
            let half = (high - low).length() / 2.0;
            let is_large = half > PROP_SHARE * ((low + high) * 0.5 - eyes).length();
            let is_near = gap < PROP_DISTANCE;
            gap < PROP_GAP || (is_near || is_large) && is_in_front(part, eyes, bots, is_near)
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
    let (sin, cos) = PROP_ANGLE.to_radians().sin_cos();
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

impl Layout {
    /// Reads a map with this scale. One that cannot be read is empty.
    pub fn read(map: &format::Map, scale: f64) -> Self {
        match map {
            format::Map::Json(text) => crate::file::json::read(text, scale),
            format::Map::Reflex(text) => crate::map::reflex::read(text),
        }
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
    pub fn account_for_all(&self, report: &mut Report) {
        for ((name, reason), count) in &self.left_out {
            let source = format!("{MAP_DATA} {count} x {name}");
            report.add(&[source], None, &[reason]);
        }
        report.expect(vec![MAP_DATA.to_owned()]);
    }

    /// Returns the path of each spawn group of a scenario with these bots, in the order of the groups,
    /// if the group has a single place with a path.
    pub fn paths(&self, top: &Settings, profiles: &Profiles, bots: &Bots) -> Vec<Option<Path>> {
        let scale = top.number("MapScale").unwrap_or(1.0);
        let (rules, _) = self.rules(top, profiles, bots);
        let paths = rules.iter().map(|(rule, _)| match rule.places[..] {
            [index] => self.places[index].path.clone().map(|path| Path {
                points: path.points.iter().map(|point| *point * scale).collect(),
                ..path
            }),
            _ => None,
        });
        paths.collect()
    }

    /// Builds the map of a scenario with these bots.
    pub fn convert(&self, top: &Settings, profiles: &Profiles, bots: &Bots) -> Sourced<Map> {
        let scale = top.number("MapScale").unwrap_or(1.0);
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
        let mut places = self.find(|place| team.may_use(place) && place.is_for(name));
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
            if count > MOST_PLACES {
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
            is_open && teams.may_use(place) && place.is_for(character)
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
fn scaled(solid: &Solid, scale: f64) -> Solid {
    Solid {
        position: solid.position * scale,
        size: solid.size * scale,
        ..solid.clone()
    }
}

/// Returns a zone with all its places and its size multiplied.
fn scaled_zone(zone: &Zone, scale: f64) -> Zone {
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

/// Returns the team of a bot in each of its slots.
fn slot_teams(top: &Settings, profiles: &Profiles, name: &str) -> Vec<Teams> {
    let teams = top.text("BotTeams").split(';').chain(std::iter::repeat(""));
    let slots = top.text("AddedBots").split(';').zip(teams);
    let slots = slots.filter(|(slot, _)| {
        let mut names = profiles.slot(slot).into_iter();
        names.any(|found| found.eq_ignore_ascii_case(name))
    });
    slots.map(|(_, team)| Teams::of(team)).collect()
}

/// Returns the teams of a bot in all of its slots.
fn bot_teams(top: &Settings, profiles: &Profiles, name: &str) -> Teams {
    let teams = slot_teams(top, profiles, name).into_iter();
    teams.fold(Teams(0), Teams::with)
}

/// Returns how far the middle of a body is from its spawn point on average.
pub(crate) fn distance_to_body(profile: &Settings) -> f64 {
    Step::read(profile).to_body().length()
}

/// Tells whether a bot is in the player's team in all of its slots.
pub(crate) fn is_mate(top: &Settings, profiles: &Profiles, name: &str) -> bool {
    let player = Teams::of(top.text("PlayerTeam"));
    let mut teams = slot_teams(top, profiles, name).into_iter();
    player != Teams(0) && teams.all(|team| team == player)
}

/// Tells whether a bot has another team than one of the others, whom it can only hurt and push then. One
/// without a team is nobody's mate.
pub(crate) fn has_enemies<'a>(
    top: &Settings,
    profiles: &Profiles,
    name: &str,
    mut others: impl Iterator<Item = &'a str>,
) -> bool {
    let own = slot_teams(top, profiles, name);
    others.any(|other| {
        let mut teams = slot_teams(top, profiles, other).into_iter();
        teams.any(|team| own.iter().any(|own| *own == Teams(0) || *own != team))
    })
}
