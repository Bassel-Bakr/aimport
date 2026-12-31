//! Reads who is in a scenario, and what they and their places are like, as the game does when a run starts (0x1411df3c0, 0x141032360,
//! 0x141032a70 and 0x141186140, docs/porting-followup.md, C-107).

use super::weapons::{arsenal, arsenal_of, looks};
use super::{abilities, adapting, controller, dresses, plain, skins};
use crate::KOVAAKS;
use crate::common::engine::pull;
use crate::common::kinds::own_name;
use crate::common::rise::shape_of;
use crate::common::waypoints::Route;
use crate::file::kinds::{BOT, CHARACTER, ROTATION};
use crate::file::profiles::Profiles;
use crate::file::recordings::Recording;
use crate::file::text::parse_vector;
use crate::map::prepared;
use crate::map::read::{Layout, Mesh, scaled, scaled_zone};
use crate::map::shells::Side;
use crate::read::characters;
use crate::zone::read as zones;
use contracts::scenario::BotKind;
use contracts::scenario::map::{Area, Effect, Map, Zone};
use contracts::scenario::profiles::{Character, Shape};
use controller::{Marks, numbers, parts};
use geometry::mesh::Placement;
use geometry::solid::{self, Solid, Surface};
use geometry::space::{Point, Rotation};
use physics::obstacles::{Block, Filling, Obstacles, Placed, Prepared, Shell, Touch};
use simulation::SIMULATION;
use simulation::arena::Stage;
use simulation::arena::bodies::{Build, Cap, Head, Husk};
use simulation::arena::health::Vigor;
use simulation::arena::jolts::Sway;
use simulation::arena::lives::Terms;
use simulation::arena::places::Place;
use simulation::arena::role::{Arsenal, Brain, Gaze, Limits, Member, Prelude, Room, Slot, Traits};
use simulation::arena::sight::Walls;
use simulation::arena::skins::Model;
use simulation::arena::turns::{Cast, Order};
use simulation::zones::figure::{Gift, Kind, Sizes};
use simulation::zones::pilot;
use simulation::zones::pilot::track::Track;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use support::settings::Settings;

/// The body of a character with all that its size decides.
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// Its shape.
    shape: Shape,
    /// Half of its width.
    radius: f64,
    /// Its height without its head.
    height: f64,
    /// Its head, if it has one.
    head: Option<Head>,
    /// The least and the most that it is away from its place.
    offset: [Point; 2],
}

impl Frame {
    /// Reads the body of a character from a scenario, which is so old that its offsets are turned or not. A ball is as high as it is wide,
    /// and one that is written higher appears higher (0x141186140).
    fn read(body: &Settings, is_turned: bool) -> Self {
        let number = |key| body.signed(key);
        let ends = ["SpawnOffsetMin", "SpawnOffsetMax"].map(|key| body.get(key).map(parse_vector));
        let fixed = ["SpawnXOffset", "SpawnYOffset", "VerticalSpawnOffset"].map(number);
        let mut offset = match ends {
            [Some(low), Some(high)] => [low, high],
            _ => [Point::from(fixed); 2],
        };
        if is_turned {
            offset = offset.map(|Point { x, y, z }| Point::new(-y, x, z));
        }
        let (radius, mut height) = (number("MainBBRadius"), number("MainBBHeight"));
        let shape = shape_of(body.text("MainBBType"));
        if shape == Shape::Sphere {
            let rise = Point::new(0.0, 0.0, (height - 2.0 * radius).max(0.0));
            offset = offset.map(|end| end + rise);
            height = 2.0 * radius;
        }
        let head = body.flag("MainBBHasHead").then(|| Head {
            radius: number("MainBBHeadRadius"),
            gap: number("MainBBHeadOffset"),
        });
        Self {
            shape,
            radius,
            height,
            head,
            offset,
        }
    }

    /// Returns the height of its capsule while it stands upright, which holds its head too (0x141073510).
    fn whole(&self) -> f64 {
        let head = self.head.map_or(0.0, |head| 2.0 * head.radius + head.gap);
        self.height + head
    }

    /// Returns how far the middle of its body without its head is below its middle.
    fn lift(&self) -> f64 {
        self.head.map_or(0.0, |head| head.radius + head.gap / 2.0)
    }

    /// Returns the profile of the shapes that everything hits (0x141073510 and 0x14104ea50), with the meshes of a model that is made of them, or else
    /// with the usual ones. A character that got nothing from a profile keeps those with which the game made it. The head of a ball stays where it is.
    fn flesh(&self, body: &Settings, gift: Gift) -> Husk {
        let model = body.text("CharacterModel");
        let has_model = gift != Gift::Nothing;
        let rise = if self.shape == Shape::Sphere {
            [self.radius, 0.0]
        } else {
            [0.0, self.height / 2.0]
        };
        Husk {
            shape: self.shape,
            radius: self.radius,
            height: self.height,
            lift: -self.lift(),
            cap: self.head.map(|head| Cap {
                radius: head.radius,
                rise: [head.gap + head.radius + rise[0], rise[1]],
            }),
            has_head: self.head.is_some(),
            usual: dresses::usual(),
            dress: dresses::of(model)
                .or_else(dresses::usual)
                .filter(|_| has_model),
            trim: dresses::trim(model),
        }
    }

    /// Returns the profile of the shapes that only projectiles hit (0x141072490). Their middle is that of the body, and their head sits on
    /// that body as well, by the sizes that are written for it even if it has no head.
    fn husk(&self, body: &Settings) -> Husk {
        let number = |key| body.signed(key);
        let shape = shape_of(body.text("ProjBBType"));
        let gaps = ["MainBBHeadRadius", "MainBBHeadOffset", "ProjBBHeadOffset"].map(number);
        let trunk = if shape == Shape::Sphere {
            self.radius
        } else {
            number("MainBBHeight") / 2.0
        };
        Husk {
            shape,
            radius: number("ProjBBRadius"),
            height: number("ProjBBHeight"),
            lift: -self.lift(),
            cap: body.flag("ProjBBHasHead").then(|| Cap {
                radius: number("ProjBBHeadRadius"),
                rise: [gaps.iter().sum(), trunk],
            }),
            has_head: self.head.is_some(),
            usual: None,
            dress: None,
            trim: None,
        }
    }

    /// Returns its sizes for a character (0x141066280).
    fn sizes(&self, body: &Settings) -> Sizes {
        let is_ball = self.shape == Shape::Sphere;
        let trunk = if is_ball { self.radius } else { self.height };
        let crown = self
            .head
            .map_or(0.0, |head| (2.0 * head.radius + head.gap).max(0.0));
        Sizes {
            trunk: self.height,
            radius: self.radius,
            low: body.signed("CrouchHeightModifier"),
            feet: trunk / 2.0 + crown,
            eyes: parse_vector(body.text("CameraOffset")),
            gap: self.head.map(|head| head.gap),
            is_ball,
            lift: self.lift(),
        }
    }
}

/// A character of a scenario before it is on its map.
struct Draft<'a> {
    /// The name of its character.
    name: String,
    /// The number of the bot in its rotation whose character it has.
    whose: usize,
    /// Whether the scenario has no profile of its own character.
    keeps: bool,
    /// The profile of the character that it has.
    body: Settings<'a>,
    /// What it got from that.
    gift: Gift,
    /// The profile of the bot, if it is one.
    bot: Option<Settings<'a>>,
    /// How it moves.
    character: Character,
    /// Its controller, if it is a bot.
    brain: Option<Brain>,
    /// Its weapons.
    arsenal: Arsenal,
    /// Whether the scenario lacks something of it.
    is_missing: bool,
    /// The number of its kind among the bots of the neutral scenario, if it is there.
    role: Option<usize>,
    /// The name for which the scenario has no bot, if this is what the game makes instead.
    absent: Option<String>,
}

/// The characters that take a place in the list of a scenario one after the other.
struct Entry<'a> {
    /// These characters.
    drafts: Vec<Draft<'a>>,
    /// Those of them again that keep the character of the last one, each with that of every one of them. It is empty if nobody does that.
    heirs: Vec<Vec<Draft<'a>>>,
    /// How they follow each other, if it is a rotation.
    cast: Option<Cast>,
    /// How many names of movement profiles they have together.
    names: usize,
    /// The number of their team.
    team: i32,
    /// How many lives they have together.
    lives: i64,
    /// Whether the game puts its model on anew as a run begins.
    is_refitted: bool,
    /// Whether the scenario has a bot or a whole rotation for it.
    has_file: bool,
}

/// Who takes a place in the list of a scenario.
struct Lineup<'a> {
    /// The bots, or the names of those that are not there. All after the first one of these count as if they were not there either.
    bots: Vec<Result<Settings<'a>, String>>,
    /// How they follow each other, if it is a rotation.
    cast: Option<Cast>,
}

impl Lineup<'_> {
    /// Tells whether all of its bots are there. If not, the game makes a bot with the settings that all begin with (0x141034ee0 and
    /// 0x1410322c0).
    fn is_whole(&self) -> bool {
        self.bots.iter().all(Result::is_ok)
    }
}

/// What a scenario says about everybody in it.
pub(crate) struct Crew<'a> {
    /// Seconds of a frame of the game.
    pub(crate) beat: f64,
    /// The player and the bots.
    entries: Vec<Entry<'a>>,
    /// Whether the scenario is a challenge.
    is_challenge: bool,
    /// The only bot that the game makes for free play if it is none, if the scenario has a profile for that.
    lone: Option<Entry<'a>>,
    /// The recording that the player repeats each time that he appears, if there is one.
    first: Option<Arc<Track>>,
    /// How many numbers its aim profiles have, which are those of its sections.
    sights: usize,
    /// Whether nothing hurts the player, and whether nothing hurts bots.
    are_safe: [bool; 2],
    /// Whether the scenario is so old that the game turns its offsets.
    is_turned: bool,
    /// What ends a run.
    limits: Limits,
    /// Whether it blocks cheats, and whether nobody knows where targets will be.
    blocks: [bool; 2],
}

/// Returns the start of a name before its first dot, which is all that the game looks at (0x141032360).
fn stem(name: &str) -> &str {
    name.split_once('.').map_or(name, |(stem, _)| stem)
}

/// Returns the profile of the character with a name, and what a character gets from it. Without one, it stays as the game makes it (0x14106f7a0).
fn body<'a>(profiles: &Profiles<'a>, name: &str) -> (Settings<'a>, Gift) {
    let own = plain::character(profiles, name);
    let gift = if own.is_some() {
        Gift::All
    } else {
        Gift::Nothing
    };
    (
        own.unwrap_or_else(|| CHARACTER.with(&KOVAAKS.play.bare)),
        gift,
    )
}

/// Reads a bot, with the character that has another name if it keeps that of the last one in its rotation. One that lacks something gets a controller that
/// never leads it.
fn bot<'a>(
    profiles: &Profiles<'a>,
    (bot, last): (Settings<'a>, Option<&str>),
    marks: &mut Marks,
    recordings: &[Recording],
    version: &str,
) -> Draft<'a> {
    let name = bot.text("CharacterProfile").to_owned();
    let keeps = plain::character(profiles, &name).is_none();
    let (body, gift) = body(profiles, last.unwrap_or(&name));
    let brain = controller::brain(profiles, [&bot, &body], marks, recordings);
    let own = arsenal_of(profiles, [&bot, &body], version);
    let is_missing = brain.is_none() || own.is_none();
    let none = || controller::brain(profiles, [&BOT.plain(None), &body], marks, recordings);
    Draft {
        brain: brain.or_else(none),
        is_missing,
        keeps,
        arsenal: own.unwrap_or_default(),
        ..draft(name, (body, gift), Some(bot))
    }
}

/// Reads those bots of a rotation again that keep the character of the last one because the scenario has no profile of their own (0x14106f7a0), each with
/// the character of every bot, in the order of these.
fn heirs<'a>(
    profiles: &Profiles<'a>,
    drafts: &[Draft<'a>],
    mut read: impl FnMut(Settings<'a>, Option<&str>) -> Draft<'a>,
) -> Vec<Vec<Draft<'a>>> {
    if !drafts.iter().any(|draft| draft.keeps) {
        return Vec::new();
    }
    let heirs = drafts.iter().map(|draft| {
        let own = draft.bot.as_ref().filter(|_| draft.keeps);
        let all = drafts.iter().enumerate().filter_map(|(whose, last)| {
            let bot = plain::find(profiles, &BOT, own?.text("Name"))?;
            Some(Draft {
                whose,
                ..read(bot, Some(&last.name))
            })
        });
        all.collect()
    });
    heirs.collect()
}

/// Reads how a character moves. Its hitbox is only its capsule here, which has no other head. The arena hides it while it appears, so its jump key does not wait for that as well. Only one without a
/// profile brakes with a friction of its own (bit 0 at +0x1f0, which 0x1410717e0 clears). Its profile decides whether the friction of the air always counts, whatever
/// a dash or its death does to its gravity (+0x680 and +0x82d in 0x141072160).
fn character(name: &str, body: &Settings, gift: Gift) -> Character {
    let mut character = characters::read(name, body, false);
    character.hitbox.height = Frame::read(body, false).whole();
    character.hitbox.head = None;
    let drags = body.flag("IsFlyer") || body.signed("Gravity") <= 0.0;
    character.movement.rules.drags = Some(drags);
    if gift != Gift::All {
        character.movement.braking_friction = body.signed("BrakingFrictionFactor");
    }
    if let Some(key) = &mut character.movement.jump_key {
        let [first, _] = key.blocked;
        key.blocked = [first, first + KOVAAKS.movement_read.settling];
    }
    character
}

/// Reads a character without a controller.
fn draft<'a>(
    name: String,
    (body, gift): (Settings<'a>, Gift),
    bot: Option<Settings<'a>>,
) -> Draft<'a> {
    Draft {
        character: character(&name, &body, gift),
        name,
        whose: 0,
        keeps: false,
        body,
        gift,
        bot,
        brain: None,
        arsenal: Arsenal::default(),
        is_missing: false,
        role: None,
        absent: None,
    }
}

/// Reads the bots of an entry. A bot with its name comes before a rotation, whatever follows the first dot. The game looks up the bots of a rotation until
/// one is not there (0x141032360 and 0x141032a70). A rotation without any name would end it, so it has nobody here.
fn cast<'a>(profiles: &Profiles<'a>, name: &str) -> Option<Lineup<'a>> {
    let find = |name: &str| plain::find(profiles, &BOT, name).ok_or_else(|| name.to_owned());
    let bot = find(stem(name));
    let rotation = plain::find(profiles, &ROTATION, stem(name)).filter(|_| bot.is_err());
    let Some(rotation) = rotation else {
        return Some(Lineup {
            bots: vec![bot],
            cast: None,
        });
    };
    let mut is_known = true;
    let bots = parts(rotation.text("ProfileNames")).map(|name| {
        let bot = find(name).and_then(|bot| {
            if is_known {
                Ok(bot)
            } else {
                Err(name.to_owned())
            }
        });
        is_known = bot.is_ok();
        bot
    });
    let bots: Vec<_> = bots.collect();
    if bots.is_empty() {
        return None;
    }
    let mut weights: Vec<_> = numbers(rotation.text("ProfileWeights"))
        .into_iter()
        .map(Some)
        .collect();
    weights.resize(bots.len(), None);
    let order = if !rotation.flag("Randomized") {
        Order::InTurn
    } else if rotation.flag("AllowRepeatEntries") {
        Order::Any
    } else {
        Order::Rounds
    };
    Some(Lineup {
        bots,
        cast: Some(Cast { order, weights }),
    })
}

/// Returns the name, the team and the lives of the player. A scenario that is no challenge only names characters, of which the game takes
/// the first one, and gives the player neither a team nor lives that end (0x14106f870, 0x14106d980 and 0x141073910).
fn player<'t>(top: &'t Settings) -> (&'t str, i32, i64) {
    if top.flag("IsChallenge") {
        let [team, lives] = ["PlayerTeam", "PlayerMaxLives"].map(|key| top.signed(key));
        (top.text("PlayerProfile"), team as i32, lives as i64)
    } else {
        (
            parts(top.text("PlayerCharacters"))
                .next()
                .unwrap_or_default(),
            0,
            0,
        )
    }
}

impl<'a> Crew<'a> {
    /// Reads who is in a scenario. The list of the bots ends where that of their teams or of their lives does (0x1411df3c0).
    pub(crate) fn read(top: &Settings, profiles: &Profiles<'a>, recordings: &[Recording]) -> Self {
        let version = top.get("GameVersion").unwrap_or(&KOVAAKS.play.unnamed);
        let list = |key| top.get(key).map(numbers).unwrap_or_default().into_iter();
        let (name, team, lives) = player(top);
        let (body, gift) = body(profiles, name);
        let is_refitted = top.flag("DisableCharacterSkinOverrides");
        let is_sized = gift == Gift::Nothing && is_refitted;
        let gift = if is_sized { Gift::Sizes } else { gift };
        let first = controller::first(&body, recordings);
        let arsenal = arsenal(profiles, &body, version);
        let player = draft(name.to_owned(), (body, gift), None);
        let player = Entry {
            drafts: vec![Draft { arsenal, ..player }],
            heirs: Vec::new(),
            cast: None,
            names: 0,
            team,
            lives,
            is_refitted,
            has_file: true,
        };
        let bots = parts(top.text("AddedBots")).zip(list("BotTeams").zip(list("BotMaxLives")));
        let entry = |(name, (team, lives))| {
            let lineup = cast(profiles, name)?;
            let has_file = lineup.is_whole();
            let Lineup { bots, cast } = lineup;
            let mut marks = Marks::default();
            let mut read =
                |it, last: Option<&str>| bot(profiles, (it, last), &mut marks, recordings, version);
            let drafts = bots.into_iter().enumerate().map(|(whose, it)| {
                let (it, absent) =
                    it.map_or_else(|name| (BOT.plain(None), Some(name)), |it| (it, None));
                Draft {
                    whose,
                    absent,
                    ..read(it, None)
                }
            });
            let drafts: Vec<_> = drafts.collect();
            let heirs = if cast.is_some() {
                heirs(profiles, &drafts, read)
            } else {
                Vec::new()
            };
            Some(Entry {
                drafts,
                heirs,
                cast,
                names: marks.count(),
                team: team as i32,
                lives: lives as i64,
                is_refitted: false,
                has_file,
            })
        };
        let is_challenge = top.flag("IsChallenge");
        let lone = parts(top.text("BotCharacters"))
            .next()
            .filter(|_| !is_challenge);
        let mut turned = KOVAAKS.play.turned.iter();
        Self {
            beat: KOVAAKS.play.beat,
            entries: [player].into_iter().chain(bots.filter_map(entry)).collect(),
            is_challenge,
            lone: lone.and_then(|name| entry((name, (0.0, 0.0)))),
            first,
            sights: profiles.sections.len(),
            are_safe: ["InvinciblePlayer", "InvincibleBots"].map(|key| top.flag(key)),
            is_turned: turned.any(|start| version.starts_with(start)),
            limits: adapting::limits(top, profiles),
            blocks: ["BlockCheats", "BlockProjectilePredictors"].map(|key| top.flag(key)),
        }
    }

    /// Finds the kind of each bot by its name, which says how it looks. One that a conversion has divided for its slopes looks the same in all parts.
    pub(crate) fn number(&mut self, kinds: &[BotKind]) {
        let drafts = self.entries.iter_mut().flat_map(|entry| {
            entry
                .drafts
                .iter_mut()
                .chain(entry.heirs.iter_mut().flatten())
        });
        for draft in drafts {
            let name = draft
                .absent
                .as_deref()
                .or_else(|| draft.bot.as_ref().map(|bot| bot.text("Name")));
            draft.role = name.and_then(|name| {
                let is_its = |kind: &BotKind| {
                    [&kind.name, own_name(&kind.name)]
                        .iter()
                        .any(|own| own.eq_ignore_ascii_case(name))
                };
                kinds.iter().position(is_its)
            });
        }
    }

    /// Returns why the models of characters are not known that shots should hit, in the order of the characters and each reason once.
    pub(crate) fn troubles(&self) -> Vec<String> {
        let drafts = self.entries.iter().flat_map(|entry| {
            entry
                .drafts
                .iter()
                .map(|draft| (entry.cast.is_none(), draft))
        });
        let mut troubles = Vec::new();
        let trouble = |(keeps_mesh, draft): (bool, &Draft)| {
            let is_raw = keeps_mesh && draft.gift != Gift::All;
            if is_raw {
                skins::raw_trouble()
            } else {
                skins::trouble(&draft.body)
            }
        };
        for trouble in drafts.filter_map(trouble) {
            let trouble = format!("{} {trouble}.", KOVAAKS.play.helpless);
            if !troubles.contains(&trouble) {
                troubles.push(trouble);
            }
        }
        troubles
    }

    /// Returns that shots hit the simple shapes of some characters although their models have others, with each reason once.
    pub(crate) fn plain_shapes(&self) -> Vec<String> {
        let drafts = self.entries.iter().flat_map(|entry| &entry.drafts);
        let models = drafts
            .filter(|draft| !draft.body.flag("MeshHitDetection"))
            .map(|draft| draft.body.text("CharacterModel"));
        let mut texts = Vec::new();
        for trouble in models.filter_map(dresses::trouble) {
            let trouble = if trouble.is_empty() {
                trouble
            } else {
                format!("{} {trouble}.", KOVAAKS.play.helpless)
            };
            for text in [SIMULATION.arena_skins.unplayed.clone(), trouble] {
                if !text.is_empty() && !texts.contains(&text) {
                    texts.push(text);
                }
            }
        }
        texts
    }

    /// Puts everybody on a map, and the only bot of free play behind them if the scenario has one.
    fn slots(
        &'a self,
        profiles: &Profiles,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Vec<Slot<'a>> {
        let put = |drafts: &'a [Draft<'a>]| {
            let mut members: Vec<_> = drafts
                .iter()
                .map(|draft| self.member(draft, profiles, map, obstacles))
                .collect();
            self.show(&mut members, drafts);
            members
        };
        let slots = self.entries.iter().chain(&self.lone).map(|entry| Slot {
            members: put(&entry.drafts),
            heirs: entry.heirs.iter().map(|heirs| put(heirs)).collect(),
            cast: entry.cast.clone(),
            names: entry.names,
            team: entry.team,
            lives: entry.lives,
            is_refitted: entry.is_refitted,
            has_file: entry.has_file,
        });
        slots.collect()
    }

    /// Gives the bots of a rotation the models that they only show, if one of them is hit at its model and that has an animation, or at that of the last
    /// bot.
    fn show(&self, members: &mut [Member], drafts: &[Draft]) {
        if !members
            .iter()
            .any(|member| member.dances() || member.borrows())
        {
            return;
        }
        let members = members.iter_mut().zip(drafts);
        for (member, draft) in members.filter(|(member, _)| member.model.is_none()) {
            member.shown = Some(self.model(&draft.body));
        }
    }

    /// Returns the model of a character with a profile.
    fn model(&self, body: &Settings) -> Model {
        let frame = Frame::read(body, self.is_turned);
        skins::model(
            body,
            (frame.shape, [frame.radius, frame.height]),
            frame.head,
        )
    }

    /// Puts a character on a map.
    fn member(
        &'a self,
        draft: &'a Draft,
        profiles: &Profiles,
        map: &'a Map,
        obstacles: &'a Obstacles,
    ) -> Member<'a> {
        let body = &draft.body;
        let number = |key| body.signed(key);
        let flag = |key| body.flag(key);
        let frame = Frame::read(body, self.is_turned);
        let skills = abilities::skills_of(profiles, draft.bot.as_ref(), body, self.beat);
        let [is_player_safe, are_bots_safe] = self.are_safe;
        let is_safe = match &draft.bot {
            Some(_) => are_bots_safe || flag("InvincibleBots"),
            None => is_player_safe || flag("InvinciblePlayer"),
        };
        let [angle, distance] = ["BlockSpawnFOV", "BlockSpawnDistance"].map(number);
        let has_gaze = draft.bot.is_none() && angle > 0.0 && distance > 0.0;
        let flies = flag("IsFlyer");
        let jets = flag("HasJetpack");
        Member {
            name: draft.name.clone(),
            whose: draft.whose,
            keeps: draft.keeps,
            role: draft.role,
            kind: Kind::new(&draft.character, frame.sizes(body), skills, map, obstacles)
                .given(draft.gift),
            build: Build {
                head: frame.head,
                flesh: frame.flesh(body, draft.gift),
                husk: frame.husk(body),
                is_only_head: flag("HeadshotOnly"),
            },
            model: skins::is_hit(body).then(|| self.model(body)),
            shown: (draft.gift != Gift::All).then(skins::raw).flatten(),
            corpse: skins::corpse(body).filter(|_| draft.gift != Gift::Nothing),
            looks: looks(profiles, body)
                .into_iter()
                .map(|look| look.map(str::to_owned))
                .collect(),
            lift: skins::lift(
                body,
                (frame.shape, [frame.radius, frame.height]),
                frame.head,
            ),
            vigor: Vigor {
                most: number("MaxHealth"),
                gain: number("HealthRegenPerSec"),
                pause: number("HealthRegenDelay"),
                is_safe,
                spares_itself: flag("BlockSelfDamage"),
                spares_mates: flag("BlockTeamDamage"),
            },
            terms: Terms {
                delay: ["MinRespawnDelay", "MaxRespawnDelay"].map(number),
                is_least: draft
                    .bot
                    .as_ref()
                    .is_none_or(|bot| bot.flag("UseMinimumRespawnTime")),
                fading: number("RespawnAnimationDuration"),
                group: draft
                    .bot
                    .as_ref()
                    .map_or(0, |bot| bot.signed("SpawnGroup") as i64),
            },
            room: Room {
                width: frame.radius,
                apart: number("BlockedSpawnRadius"),
                offset: frame.offset,
                lift: frame.height,
                is_loose: flag("DisableCharacterCollision"),
            },
            gaze: has_gaze.then(|| Gaze {
                angle,
                distance,
                is_inverted: flag("InvertBlockedSpawn"),
            }),
            traits: Traits {
                protection: number("RespawnInvulnTime"),
                lightness: number("DamageKnockbackFactor"),
                theft: number("LifeStealPercent"),
                bounty: number("HealthRegainedonkill"),
                patience: number("AbilityGlobalCooldown"),
                jets,
                climbs_by_key: if flies {
                    !flag("FlightObeysPitch")
                } else {
                    jets
                },
                is_uncounted: draft
                    .bot
                    .as_ref()
                    .is_some_and(|bot| bot.flag("DisableScoring")),
                sway: Sway {
                    time: number("ViewBobTime"),
                    angle: number("ViewBobAngleAdjustment"),
                    lift: number("ViewBobCameraZOffset"),
                    moves_shots: flag("ViewBobAffectsShots"),
                },
                behind: flag("ThirdPersonCamera").then(|| {
                    let offset = parse_vector(body.text("TPSOffset"));
                    [number("TPSArmLength"), offset.y, offset.z]
                }),
            },
            arsenal: draft.arsenal.clone(),
            needs_head: flag("HeadshotOnly"),
            brain: draft.brain.clone(),
            is_missing: draft.is_missing,
        }
    }
}

/// The map of a scenario as the game builds it.
pub(crate) struct Ground {
    /// What is on it.
    map: Map,
    /// Where characters appear.
    places: Vec<Place>,
    /// The way that starts at each of these places.
    routes: Arc<[pilot::Route]>,
    /// The height of its lowest corner.
    lowest: f64,
    /// What stops characters.
    bodies: Obstacles,
    /// What stops everything.
    blocks: Obstacles,
    /// What nobody can see through.
    screens: Obstacles,
    /// What has the type `WorldStatic`.
    statics: Obstacles,
    /// Why some of its meshes are only close to those of the game.
    troubles: Vec<String>,
}

/// Returns a way with all its waypoints multiplied.
fn route(route: &Route, scale: f64) -> pilot::Route {
    let stops = route.stops.iter().map(|stop| pilot::Stop {
        place: stop.place * scale,
        wait: stop.wait,
    });
    pilot::Route {
        stops: stops.collect(),
        loops: route.loops,
        is_named: route.is_named,
    }
}

/// Tells whether AimPort only has something close to a mesh by itself.
fn is_only_close(name: &prepared::Name) -> bool {
    match name {
        prepared::Name::Prop(_) => true,
        prepared::Name::Brush(name) => KOVAAKS.map_shells.unordered.contains(name),
    }
}

/// A mesh of a map with what the game has prepared of it, or why that is not known.
type Found<'a> = (&'a Mesh, Result<Arc<Prepared>, Option<String>>);

/// Returns why some meshes of a map are only close to those of the game, for what has been found of each one. Most brushes are as good without that but
/// for a few edges, so only props and domes count if nobody can look for them.
fn troubles(found: &[Found]) -> Vec<String> {
    let texts = &KOVAAKS.play;
    let mut troubles = Vec::new();
    for (mesh, found) in found {
        let trouble = match found {
            Err(Some(reason)) => Some(format!("{} {reason}.", texts.helpless)),
            Err(None) if is_only_close(&mesh.name) => Some(texts.approximated.clone()),
            _ => None,
        };
        let trouble = trouble.filter(|trouble| !troubles.contains(trouble));
        troubles.extend(trouble);
    }
    troubles
}

/// Returns the boxes that the library of shapes has for what kills below a map, and for all zones of that (`TriggerRespawner`, `SpawnableJumpPad`,
/// `SpawnableTeleporter` and `SpawnableHurtKillVolume`), each with the place of the next body, with who touches it and with the number of its zone, which is
/// the one after all zones for what kills below. The first one is there before a map
/// is loaded, and moves below its lowest corner then (0x1411129d0). A zone that hurts has two: its mesh is that of a `Cube`, which also has triangles
/// (0x142ea2320).
fn boxes<'a>(
    zones: impl Iterator<Item = (&'a Zone, Option<Zone>, usize)>,
    lowest: f64,
) -> Vec<(usize, Solid, Touch, usize)> {
    let place = &SIMULATION.arena_place;
    let solid = |position: Point, rotation: Rotation, size: Point| Solid {
        shape: solid::Shape::Box,
        position,
        rotation,
        size,
        surface: Surface::Scenery,
    };
    let pit = solid(
        Point::new(0.0, 0.0, lowest - place.depth),
        Rotation::default(),
        place.pit.into(),
    );
    let zones: Vec<_> = zones.collect();
    let all = zones.len();
    let zones = zones
        .into_iter()
        .enumerate()
        .flat_map(|(number, (zone, mesh, place))| {
            let parts = [Some(zone.clone()), mesh].into_iter().flatten();
            parts.map(move |part| {
                (
                    place,
                    solid(part.position, part.rotation, part.size),
                    touch(zone),
                    number,
                )
            })
        });
    [(0, pit, Touch::All, all)]
        .into_iter()
        .chain(zones)
        .collect()
}

/// Returns which capsules touch a zone on their way, by the kinds of bodies that both answer to: `SpawnableHurtKillVolume` only hears of the parts of a
/// body, and the others also of a capsule, which only answers if it cannot move through others (0x1410717e0, 0x142b80c70).
fn touch(zone: &Zone) -> Touch {
    if matches!(zone.effect, Effect::Hurt(_)) {
        Touch::Nobody
    } else {
        Touch::Solid
    }
}

impl Ground {
    /// Builds the map of a scenario with this scale. What stops only some things is a part of the same tree of the library of shapes as all others, and
    /// so are the zones, also if they stop nothing.
    pub(crate) fn new(layout: &Layout, scale: f64) -> Self {
        let objects = || {
            layout
                .objects
                .iter()
                .zip(&layout.scales)
                .map(|(zone, own)| (scaled_zone(zone, scale), *own * scale))
        };
        let map = Map {
            solids: (0..layout.solids.len())
                .map(|index| scaled(layout.real(index), scale))
                .collect(),
            zones: objects()
                .map(|(zone, own)| zones::bodily(zone, own))
                .collect(),
            ..Map::default()
        };
        let places = layout.places.iter().map(|place| {
            let [mask, ..] = place.teams.0.to_le_bytes();
            let [roll, pitch, yaw] = place.area.rotation.degrees();
            let names = place.characters.split(',').filter(|name| !name.is_empty());
            Place {
                area: Area {
                    position: place.area.position * scale,
                    size: place.extent * scale,
                    ..place.area
                },
                is_volume: place.is_volume,
                view: [yaw, pitch, roll],
                teams: mask,
                names: (!place.characters.is_empty()).then(|| names.map(str::to_owned).collect()),
                weight: place.area.weight,
            }
        });
        let found: Vec<_> = layout
            .meshes
            .iter()
            .map(|mesh| (mesh, prepared::find(&mesh.name)))
            .collect();
        let known = found
            .iter()
            .filter_map(|(mesh, found)| Some((*mesh, found.as_ref().ok()?)));
        let known: Vec<_> = known.collect();
        let is_known = |index: usize| known.iter().any(|(mesh, _)| mesh.solids.contains(&index));
        let veils = layout
            .veils
            .iter()
            .enumerate()
            .filter(|(index, _)| !known.iter().any(|(mesh, _)| mesh.veil == Some(*index)));
        let veils = veils.map(|(_, (place, solids))| {
            (
                *place,
                solids.iter().map(|solid| scaled(solid, scale)).collect(),
            )
        });
        let place = |index: usize| layout.place(index);
        let enlarged = |sides: &[Side]| {
            sides
                .iter()
                .map(|side| side.iter().map(|corner| *corner * scale).collect())
                .collect()
        };
        let is_there = |index: usize| {
            map.solids
                .get(index)
                .is_some_and(|solid| solid.surface != Surface::Scenery)
        };
        let covered = layout
            .shells
            .iter()
            .filter(|(all, _)| is_there(all.start) && !is_known(all.start));
        let shells = covered.map(|(all, sides)| Shell {
            place: place(all.start),
            sides: enlarged(sides),
            names: layout.names.get(&all.start).cloned(),
            filling: layout.mesh(all.start).1,
            at: layout.origins.get(&all.start).copied(),
            turn: layout.turns.get(&all.start).copied(),
        });
        let flats = layout
            .flats
            .iter()
            .filter(|flat| flat.surface != Surface::Scenery)
            .map(|flat| Shell {
                place: flat.place,
                sides: enlarged(&flat.sides),
                names: Some(flat.names.clone()),
                filling: Filling::Closed,
                at: Some(flat.at),
                turn: flat.turn,
            });
        let solids = map.solids.iter().enumerate();
        let solids = solids.filter(|(index, _)| {
            is_there(*index) && !layout.is_covered(*index) && !is_known(*index)
        });
        let blocks = solids.map(|(index, solid)| {
            let (mesh, filling) = layout.mesh(index);
            Block {
                place: place(index),
                mesh,
                solid,
                filling,
                lengths: layout.lengths(index),
            }
        });
        let placed = known
            .iter()
            .filter(|(mesh, _)| mesh.veil.is_some() || is_there(mesh.solids.start));
        let placed = placed.map(|(mesh, prepared)| Placed {
            place: mesh
                .veil
                .map_or_else(|| place(mesh.solids.start), |index| layout.veils[index].0),
            mesh: prepared,
            at: Placement {
                position: mesh.at.position * scale,
                scale: mesh.at.scale * scale,
                ..mesh.at
            },
            turn: mesh.turn,
        });
        let lowest = layout.lowest.unwrap_or_default() * scale;
        let meshes = objects().map(|(zone, own)| zones::meshed(zone, own));
        let zones = map
            .zones
            .iter()
            .zip(meshes)
            .zip(layout.places_before.iter().copied());
        let zones = boxes(
            zones.map(|((zone, mesh), place)| (zone, mesh, place)),
            lowest,
        );
        let guests = zones
            .iter()
            .map(|(place, solid, touch, zone)| (*place, solid, *touch, *zone));
        let whole = Obstacles::filled(blocks)
            .with_shells(shells.chain(flats))
            .with_veils(veils)
            .with_meshes(placed)
            .among(guests);
        let voids = layout
            .voids
            .iter()
            .map(|(place, room)| (*place, room.map(|end| end * scale)));
        let whole = whole.with_voids(voids);
        let mut surfaces = BTreeMap::new();
        surfaces.extend(
            map.solids
                .iter()
                .enumerate()
                .map(|(index, solid)| (place(index), solid.surface)),
        );
        surfaces.extend(layout.flats.iter().map(|flat| (flat.place, flat.surface)));
        let filled = |stops: fn(Surface) -> bool| {
            whole.only(|place| surfaces.get(&place).is_none_or(|surface| stops(*surface)))
        };
        let statics = layout.statics.iter().cloned().flatten().map(place);
        let statics = statics.chain(layout.flats.iter().map(|flat| flat.place));
        let statics: BTreeSet<_> = statics
            .chain(layout.veils.iter().map(|(place, _)| *place))
            .collect();
        Self {
            places: places.collect(),
            routes: layout
                .places
                .iter()
                .map(|place| route(&place.route, scale))
                .collect(),
            lowest,
            bodies: filled(Surface::stops_characters),
            blocks: filled(Surface::is_solid),
            screens: filled(Surface::stops_shots),
            statics: whole.only(|place| {
                statics.contains(&place)
                    && surfaces
                        .get(&place)
                        .is_none_or(|surface| surface.is_solid())
            }),
            troubles: troubles(&found),
            map,
        }
    }

    /// Returns why some of its meshes are only close to those of the game.
    pub(crate) fn troubles(&self) -> &[String] {
        &self.troubles
    }

    /// Returns what stops characters.
    pub(crate) fn into_bodies(self) -> Obstacles {
        self.bodies
    }

    /// Puts everybody on it.
    pub(crate) fn slots<'a>(&'a self, crew: &'a Crew<'a>, profiles: &Profiles) -> Vec<Slot<'a>> {
        crew.slots(profiles, &self.map, &self.bodies)
    }

    /// Returns the scenario with everybody on it.
    pub(crate) fn stage<'a>(&'a self, crew: &Crew, slots: &'a [Slot<'a>]) -> Stage<'a> {
        let (slots, lone) = slots.split_at(crew.entries.len());
        Stage {
            slots,
            prelude: if crew.is_challenge {
                Prelude::Whole
            } else {
                Prelude::Lone(lone.first())
            },
            places: &self.places,
            routes: self.routes.clone(),
            first: crew.first.clone(),
            zones: &self.map.zones,
            lowest: self.lowest,
            walls: Walls {
                bodies: &self.bodies,
                blocks: &self.blocks,
                screens: &self.screens,
                statics: &self.statics,
            },
            rules: controller::rules(),
            limits: crew.limits,
            blocks: crew.blocks,
            sights: crew.sights,
            pull: pull(),
            beat: crew.beat,
        }
    }
}
