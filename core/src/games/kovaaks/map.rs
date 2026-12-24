//! Reads the map of a KovaaKs scenario, which is either a JSON object or a
//! Reflex map (docs/kovaaks-sce-format.md, section 5).
//!
//! One unit is 1 cm if `MapScale` is 1, which scales everything in the map, but
//! no characters. A body appears above its spawn point by its own height.

use std::collections::BTreeMap;

use super::format;
use super::profiles::{Profiles, vector};
use super::rise::Rise;
use crate::model::map::{Area, Effect, Map, Passage, Spawn, SpawnGroup, Zone};
use crate::model::solid::Solid;
use crate::model::space::{Point, bounds};
use crate::model::{Bots, Sourced};
use crate::obstacles::Obstacles;
use crate::report::Report;
use crate::settings::{Settings, parse_number, shorten};

mod bends;
mod bodies;
mod drawings;
pub(super) mod json;
pub(super) mod meshes;
pub(super) mod pieces;
mod props;
mod reflex;
mod value;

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
pub(super) struct Layout {
    /// Everything that stops something.
    pub(super) solids: Vec<Solid>,
    /// The parts of each prop that only looks good.
    props: Vec<Vec<Solid>>,
    /// Where characters can appear.
    places: Vec<Place>,
    /// The zones that do something to characters.
    pub(super) zones: Vec<Zone>,
    /// Names of the objects that are left out, with the reason and how many
    /// there are.
    left_out: BTreeMap<(String, &'static str), usize>,
    /// Ways in which the map may differ from what the file means.
    caveats: Vec<&'static str>,
}

/// A place where characters can appear.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    /// The place itself.
    area: Area,
    /// The teams that use it.
    teams: Teams,
    /// Names of the characters that use it with commas between them, or nothing if all do.
    characters: String,
    /// The way along waypoints that bots from here follow if their movement patterns say so.
    path: Option<Path>,
}

/// A way along waypoints.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Path {
    /// Where the waypoints are, in their order.
    pub points: Vec<Point>,
    /// Whether the bots go back to the first waypoint after the last one, again and again.
    pub looping: bool,
}

/// Some teams, with a bit for each one. The first team has the lowest bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Teams(u32);

impl Teams {
    /// Reads the number of a team, where 0 is no team.
    fn of(number: &str) -> Self {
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
            format::Map::Json(text) => json::read(text, scale),
            format::Map::Reflex(text) => reflex::read(text),
        }
    }

    /// Notes that an object is left out.
    fn leave_out(&mut self, name: &str, reason: &'static str) {
        *self.left_out.entry((shorten(name), reason)).or_default() += 1;
    }

    /// Adds a caveat that may be there already.
    fn add_caveat(&mut self, caveat: &'static str) {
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
    fn is_for(&self, character: &str) -> bool {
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
pub(super) fn distance_to_body(profile: &Settings) -> f64 {
    Step::read(profile).to_body().length()
}

/// Tells whether a bot is in the player's team in all of its slots.
pub(super) fn is_mate(top: &Settings, profiles: &Profiles, name: &str) -> bool {
    let player = Teams::of(top.text("PlayerTeam"));
    let mut teams = slot_teams(top, profiles, name).into_iter();
    player != Teams(0) && teams.all(|team| team == player)
}

/// Tells whether a bot has another team than one of the others, whom it can only hurt and push then. One
/// without a team is nobody's mate.
pub(super) fn has_enemies<'a>(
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

/// Tests for the places of characters.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::trainer::{Trainer, find_nothing};
    use crate::games::kovaaks::Kovaaks;
    use crate::games::kovaaks::kinds::CHARACTER;
    use crate::games::kovaaks::recorded::{Finding, Known, Row, Table, compare, compare_within};
    use crate::model::Scenario;
    use crate::model::space::Rotation;

    /// A scenario with three bots, of which two share a character.
    const SCENARIO: &str = "Timelimit=60\nPlayerProfile=Me\nMapName=m.json\nMapScale=2\n\
        AddedBots=a.bot;b.bot;mix.rot\nPlayerTeam=1\nBotTeams=2;3;2\n\
        [Bot Profile]\nName=a\nCharacterProfile=Body\n\
        [Bot Profile]\nName=b\nCharacterProfile=Body\n\
        [Bot Profile]\nName=c\nCharacterProfile=Other\n\
        [Bot Rotation Profile]\nName=mix\nProfileNames=a;c\nProfileWeights=1;1\n\
        [Character Profile]\nName=Me\nMainBBHasHead=false\nSpawnXOffset=-5\n\
        [Character Profile]\nName=Body\nMainBBHasHead=false\n\
        SpawnOffsetMin=X=-10.0 Y=0.0 Z=10.0\nSpawnOffsetMax=X=30.0 Y=0.0 Z=10.0\n\
        [Character Profile]\nName=Other\nMainBBHasHead=false\n[Map Data]\n";

    /// Builds the JSON of a spawn point.
    fn point(location: &str, yaw: i32, team: i32, characters: &str) -> String {
        format!(
            r#"{{"type":"gameObject","name":"SpawnPoint","location":"{location}",
            "rotation":"0.0, 0.0, {yaw}.0","scale":"0.2, 0.2, 0.2","properties":[
            {{"name":"TeamMask","value":{team}}},
            {{"name":"PermittedCharacterProfiles","value":"{characters}"}}]}}"#
        )
    }

    /// Reads the test scenario with some objects in its map.
    fn read(objects: &[String]) -> Scenario {
        let file = format!("{SCENARIO}{{\"objects\":[{}]}}", objects.join(","));
        let (scenario, _) = Kovaaks
            .read(file.as_bytes(), "Test", &find_nothing)
            .expect("the test scenario is valid");
        scenario
    }

    /// Returns the map of a scenario.
    fn map(scenario: &Scenario) -> &Sourced<Map> {
        scenario.geometry.as_ref().expect("KovaaKs has a map")
    }

    /// Teams, permitted characters, offsets and the scale decide where everyone
    /// appears. The scale changes the points, but as in the game no offset from them
    /// (docs/porting-followup.md, C-018). Each body here is 230 cm high.
    #[test]
    fn everyone_has_places() {
        let scenario = read(&[
            point("100.0, 50.0, 10.0", 90, 1, ""),
            point("200.0, 60.0, 20.0", 0, 2, ""),
            point("300.0, 70.0, 30.0", 0, 2, "Other, Another"),
            point("400.0, 80.0, 40.0", 0, 4, ""),
            point("500.0, 90.0, 50.0", 0, 0, ""),
        ]);
        let found = map(&scenario);
        assert_eq!(found.caveats, [""; 0]);
        let map = &found.value;
        assert_eq!(map.player_spawns.len(), 1);
        let player = map.player_spawns[0];
        assert_eq!(player.position, Point::new(195.0, 100.0, 250.0));
        let front = player.rotation.apply(Point::new(1.0, 0.0, 0.0));
        assert!((front - Point::new(0.0, 1.0, 0.0)).length() < 1e-9);
        let names: Vec<_> = map.spawn_groups.iter().map(|group| &group.bots).collect();
        assert_eq!(names, [&["a"], &["b"], &["c"]]);
        let places = |index: usize| {
            let areas = map.spawn_groups[index].areas.iter();
            areas.map(|area| (area.position, area.size)).collect()
        };
        let places: Vec<Vec<_>> = (0..3).map(places).collect();
        let size = Point::new(40.0, 0.0, 0.0);
        assert_eq!(places[0], [(Point::new(410.0, 120.0, 280.0), size)]);
        assert_eq!(places[1], [(Point::new(810.0, 160.0, 320.0), size)]);
        let none = Point::default();
        let points = [(400.0, 120.0, 270.0), (600.0, 140.0, 290.0)];
        assert_eq!(
            places[2],
            points.map(|(x, y, z)| (Point::new(x, y, z), none))
        );
    }

    /// Props that only look good are built beside and behind the player and behind the bots, but not at the
    /// player or close in front of bots.
    #[test]
    fn props_near_the_player_are_kept_beside_the_bots() {
        let count_prop = |name: &str, location: &str, scale: &str| {
            let prop = format!(
                r#"{{"type":"prop","name":"{name}","location":"{location}",
                "rotation":"0.0, 0.0, 0.0","scale":"{scale}"}}"#
            );
            let player = point("0.0, 0.0, 0.0", 0, 1, "");
            let bot = point("1000.0, 0.0, 0.0", 0, 2, "");
            let scenario = read(&[player, bot, prop]);
            let found = map(&scenario);
            let is_left_out = found.caveats.contains(&TOO_NEAR);
            (found.value.solids.len(), is_left_out)
        };
        let count = |location: &str| count_prop("Crate", location, "0.2, 0.2, 0.2");
        assert_eq!(count("0.0, 0.0, 100.0"), (0, true));
        assert_eq!(count("150.0, 0.0, 100.0"), (0, true));
        assert_eq!(count("0.0, 150.0, 100.0"), (1, false));
        assert_eq!(count("-150.0, 0.0, 100.0"), (1, false));
        assert_eq!(count("600.0, 0.0, 100.0"), (1, false));
        let window = |x: &str| {
            let place = format!("{x}, 0.0, -1000.0");
            count_prop("Window", &place, "0.01, 4.0, 8.0")
        };
        assert_eq!(window("1050.0"), (1, false));
        assert_eq!(window("950.0"), (0, true));
    }

    /// The middle of a body is above its point by its whole height, which the scale of the map
    /// does not change. A ball is at least as high as it is wide. With a head it is lower by half of
    /// what the head adds, and the eyes are at the head.
    #[test]
    fn bodies_are_above_their_points() {
        let points = [
            point("0.0, 0.0, 10.0", 0, 1, ""),
            point("0.0, 0.0, 10.0", 0, 2, ""),
        ];
        let head = "MainBBHasHead=true\nMainBBHeadRadius=20\nMainBBHeadOffset=-6\n";
        for (body, middle, eyes) in [
            ("MainBBHeight=200\n".to_owned(), 220.0, 15.0),
            (format!("MainBBHeight=200\n{head}"), 203.0, 129.0),
            (
                "MainBBType=Spheroid\nMainBBHeight=80\nMainBBRadius=30\n".to_owned(),
                100.0,
                15.0,
            ),
            (
                "MainBBType=Spheroid\nMainBBHeight=60\nMainBBRadius=50\n".to_owned(),
                120.0,
                15.0,
            ),
        ] {
            let camera = "CameraOffset=X=0.0 Y=0.0 Z=15.0\n";
            let file = format!(
                "PlayerProfile=Me\nMapName=m.json\nMapScale=2\nAddedBots=a.bot\nPlayerTeam=1\n\
                 BotTeams=2\n[Bot Profile]\nName=a\nCharacterProfile=Me\n\
                 [Character Profile]\nName=Me\nMainBBHasHead=false\n{body}{camera}[Map Data]\n{{\"objects\":[{}]}}",
                points.join(",")
            );
            let scenario = Kovaaks.read(file.as_bytes(), "Test", &find_nothing);
            let (scenario, _) = scenario.expect("the test scenario is valid");
            let map = map(&scenario);
            assert_eq!(map.value.player_spawns[0].position.z, middle, "{body}");
            assert_eq!(
                map.value.spawn_groups[0].areas[0].position.z, middle,
                "{body}"
            );
            let player = scenario.player.expect("the player is there").value;
            assert_eq!(player.character.eye_height, eyes, "{body}");
        }
    }

    /// Bots without a place of their own use those of other bots, or else those
    /// of the player.
    #[test]
    fn bots_always_have_places() {
        let player = point("100.0, 0.0, 0.0", 0, 1, "");
        let other = point("200.0, 0.0, 0.0", 0, 4, "Nobody");
        for (objects, expected) in [(vec![player.clone(), other], 410.0), (vec![player], 210.0)] {
            let scenario = read(&objects);
            let map = map(&scenario);
            let caveats = map.caveats.join(" ");
            assert!(caveats.contains("so they use others"), "{caveats}");
            let place = map.value.spawn_groups[0].areas[0];
            assert_eq!(place.position.x, expected);
        }
        assert_eq!(map(&read(&[])).value, Map::default());
    }

    /// A body appears where the settings of its character say, with the lowest and the highest
    /// random numbers.
    #[test]
    fn bodies_appear_where_the_game_puts_them() {
        Table::read("c015_c018_place").check(&[], 0, |row| {
            let step = Step::read(&row.settings(&CHARACTER, &[("MainBBHasHead", "false")]));
            let [low, high] = ["lowest dice", "highest dice"].map(|key| row.point(key).axes());
            let ends = [-0.5, 0.5].map(|end| (step.to_body() + step.size * end).axes());
            let lowest = [0, 1, 2].map(|axis| low[axis].min(high[axis]));
            let highest = [0, 1, 2].map(|axis| low[axis].max(high[axis]));
            compare(&ends.concat(), &[lowest, highest].concat())
        });
    }

    /// A turn or the size of a spawn point does not change where a body appears. It looks where the
    /// spawn point does.
    #[test]
    fn turned_points_do_not_turn_the_distance() {
        let negative = Known {
            reason: "no file has a spawn point with a negative scale, which is left out",
            has: |row| row.text("scale").starts_with('-'),
        };
        Table::read("c018_turned_place").check(&[negative], 0, |row| {
            let [pitch, yaw, roll] = row.point("pitch,yaw,roll of the spawn point").axes();
            let [location, scale] = ["place of the spawn point", "scale"].map(|key| row.text(key));
            let object = format!(
                r#"{{"type":"gameObject","name":"SpawnPoint","location":"{location}",
                "rotation":"{roll}, {pitch}, {yaw}","scale":"{scale}","properties":[]}}"#
            );
            let offset = offset(row);
            let height = row.text("MainBBHeight");
            let file = format!(
                "PlayerProfile=Me\nMapName=m.json\nAddedBots=a.bot\n[Bot Profile]\nName=a\n\
                 CharacterProfile=Me\n[Character Profile]\nName=Me\nMainBBHeight={height}\n\
                 MainBBHasHead=false\n{offset}\n[Map Data]\n{{\"objects\":[{object}]}}"
            );
            let scenario = Kovaaks.read(file.as_bytes(), "Test", &find_nothing);
            let (scenario, _) = scenario.expect("the test scenario is valid");
            let Some(group) = map(&scenario).value.spawn_groups.first() else {
                return Finding::Different("nothing".to_owned());
            };
            let area = group.areas[0];
            let dice = Point::from([0, 1, 2].map(|axis| row.dice()[axis] - 0.5));
            let place = area.position + area.size.scaled(dice);
            let turn = turn_to(area.rotation, row.point("pitch,yaw,roll of the body"));
            let found = [&place.axes()[..], &[turn]].concat();
            let expected = row.point("place of the body").axes();
            compare_within(2e-3, &found, &[&expected[..], &[0.0]].concat())
        });
    }

    /// Returns how far the axes of a turn are from those of one by its pitch, yaw and roll.
    fn turn_to(turn: Rotation, other: Point) -> f64 {
        let [pitch, yaw, roll] = other.axes();
        let other = Rotation::from_degrees(roll, pitch, yaw).axes();
        let axes = turn.axes().into_iter().zip(other);
        axes.map(|(one, other)| (one - other).length()).sum()
    }

    /// A body appears anywhere in the turned box of a volume, and then moves along the axes of the
    /// map. Volumes with a mesh of another size have no rule, as only the one of the game matters.
    #[test]
    fn volumes_put_bodies_where_the_game_does() {
        Table::read("c018_volume_place").check(&[], 21, |row| {
            let mesh = ["middle of its mesh", "half size of its mesh"].map(|key| row.point(key));
            if mesh
                != [
                    Point::default(),
                    Point::new(1.0, 1.0, 1.0) * (json::VOLUME / 2.0),
                ]
            {
                return Finding::NoRule;
            }
            let [pitch, yaw, roll] = row.point("pitch,yaw,roll of the volume").axes();
            let [location, scale] =
                ["place of the volume", "scale of the volume"].map(|key| row.text(key));
            let layout = json::read(&format!(
                r#"{{"objects":[{{"type":"gameObject","name":"SpawnVolume","location":"{location}",
                "rotation":"{roll}, {pitch}, {yaw}","scale":"{scale}"}}]}}"#
            ), 1.0);
            let ends = ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| {
                let [x, y, z] = row.point(key).axes();
                (key, format!("X={x} Y={y} Z={z}"))
            });
            let [low, high] = ends.each_ref().map(|(key, end)| (*key, end.as_str()));
            let settings = row.settings(&CHARACTER, &[low, high, ("MainBBHasHead", "false")]);
            let rule = Rule {
                places: vec![0],
                step: Step::read(&settings),
            };
            let area = layout.areas(&rule, 1.0)[0];
            let step = row.point("place of the body") - area.position;
            if !area.reach().contains(step) {
                return Finding::Different("it is out of reach".to_owned());
            }
            let dice = ["dice in the volume", "dice of the offset"].map(|key| {
                let dice = row.dice_of(key);
                Point::new(dice[0], dice[1], dice[2]) - Point::new(0.5, 0.5, 0.5)
            });
            let found =
                area.turn.apply(area.fixed_size().scaled(dice[0])) + area.spread.scaled(dice[1]);
            let turn = turn_to(area.rotation, row.point("pitch,yaw,roll of the view"));
            let found = [&found.axes()[..], &[turn]].concat();
            compare_within(1e-2, &found, &[&step.axes()[..], &[0.0]].concat())
        });
    }

    /// Returns the settings for the distance between the spawn point of a row and the body.
    fn offset(row: &Row) -> String {
        let [low, high] = ["smallest offset", "largest offset"].map(|key| row.point(key).axes());
        let keys: Vec<_> = row.text("keys of the offset").split(", ").collect();
        if let [min, max] = keys[..] {
            let vector = |[x, y, z]: [f64; 3]| format!("X={x} Y={y} Z={z}");
            format!("{min}={}\n{max}={}", vector(low), vector(high))
        } else {
            let lines = keys
                .iter()
                .zip(low)
                .map(|(key, value)| format!("{key}={value}"));
            lines.collect::<Vec<_>>().join("\n")
        }
    }
}
