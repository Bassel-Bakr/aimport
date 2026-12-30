//! Reads how the containers of a map change while a scenario is played (`LoadContainerSettings` of `Container`).

use super::curve;
use crate::AIMBEAST;
use crate::common::blocks::CUBE;
use crate::common::listed::Thing;
use crate::file::files::Profile;
use crate::map::read::containers::{CONTAINERS, DEADLY, LAST, NUMBER, PLACE, mesh_of, solids};
use geometry::mesh::Placement;
use geometry::space::{Point, Rotation};
use physics::heights::lots::Lots;
use physics::obstacles::Mesh;
use simulation::stage::containers::{Change, Container, Cue, Cycle, Ease, Touch};

/// Where nothing has moved, turned or stretched a block.
const STILL: Placement = Placement {
    position: Point::new(0.0, 0.0, 0.0),
    rotation: Rotation {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    },
    scale: Point::new(1.0, 1.0, 1.0),
};

/// Reads all of them. Those in old maps may do nothing to the player.
pub(super) fn containers(map: &Profile, spares_player: bool) -> Vec<Container> {
    let all = Thing::all(map, CONTAINERS, PLACE);
    let all = all.iter().map(|container| Container {
        place: container.place,
        shape: solids(container, &STILL),
        touch: touch(container.whole(NUMBER), spares_player),
        cue: cue(container),
        change: change(container),
        ball: ball(container),
    });
    all.collect()
}

/// Returns their meshes, in their order and where they are at first.
pub(super) fn meshes(map: &Profile) -> Vec<Option<Mesh>> {
    let all = Thing::all(map, CONTAINERS, PLACE);
    all.iter()
        .enumerate()
        .map(|(number, container)| mesh_of(number, container))
        .collect()
}

/// Returns what a block with a number does to whoever touches it, if it does something (`CheckKill` 6038, `CheckEndGame` 5918).
fn touch(number: i32, spares_player: bool) -> Option<Touch> {
    [DEADLY, LAST].contains(&number).then(|| Touch {
        ends: CUBE.ends(),
        ends_run: number == LAST,
        spares_player,
    })
}

/// Returns the radius of the ball that a container stands for: a square plate that ends the run, moves, and is as thin as those that show how wide a deadly bot is (`zone::movers`).
fn ball(container: &Thing) -> Option<f64> {
    let numbers = &AIMBEAST.zone_movers;
    let [low, high] = CUBE.ends();
    let [wide, deep, high] = (high - low).scaled(container.place.scale).axes();
    let is_square = (wide - deep).abs() <= numbers.even;
    let is_plate = is_square && high <= numbers.plate + numbers.even;
    let moves = matches!(change(container), Some(Change::Cycle(_)));
    (container.whole(NUMBER) == LAST && moves && is_plate).then_some(wide / 2.0)
}

/// Reads a text in capitals, because the game compares all texts of a container in any case (`NotEqual_StriStri` in `Container` 2611 to 4891).
fn name(container: &Thing, key: &str) -> String {
    container.text(key).to_ascii_uppercase()
}

/// Reads what lets it change (`InitiateContainer` 3424, `PlaySessionTimeEventIfAvailable` 2973, `PlayKillCountEventIfAvailable` 2818).
fn cue(container: &Thing) -> Option<Cue> {
    match name(
        container,
        "EventTrigger_29_98F134434A1548476B466D8BB4C7C35D",
    )
    .as_str()
    {
        "TIMER" => Some(Cue::Timer {
            time: container.number("EventTimer_34_74E4823847AFDFD283B001B99DC87FD7"),
            delay: container.number("InitialStartDelay_99_EE63FFE0437DDAB12A6A6B8A65B67F51"),
            chance: container.number("EventChance_32_3004C0394137F7059F6ADDBC312CC787"),
        }),
        "SESSION TIME" => {
            let seconds =
                container.whole("SessionTimeRequired_74_61B4739B4B648C279DA09D9449DD610E");
            match container
                .text("SessionTimeLessMore_102_8B854F9D41D1A2C009F731823D09C863")
                .as_str()
            {
                ">" => Some(Cue::Above(f64::from(seconds))),
                "<" => Some(Cue::Below(f64::from(seconds))),
                _ => None,
            }
        }
        "KILL COUNT" => Some(Cue::Kills(f64::from(
            container.whole("KillsRequired_72_6B2C1EAD4607682E8D4BD78113A49AF4"),
        ))),
        _ => None,
    }
}

/// Reads how it changes (`PlayEvent` 3507).
fn change(container: &Thing) -> Option<Change> {
    let stays = !container.is_on("DisableCollisionsOnHide?_60_B4E5AF8F4E0D001F09908E9B2DE96847");
    match name(
        container,
        "EventTriggered_38_86050C644D5367B0163105982B9ABABD",
    )
    .as_str()
    {
        "CHANGE TRANSFORM (CYCLE)" => Some(Change::Cycle(Cycle {
            places: places(container),
            is_random: container
                .is_on("RandomizeTransformsCycle?_54_2649443E48ADA992D797559904614F13"),
            repeats: name(
                container,
                "OnTransformsEndCycle_50_1FA9C190438343A6AA9CCEBEBAD85BD1",
            ) == "LOOP",
            time: container
                .number("TransformsInterpolationSpeed_57_3CED9C314C8FC93F204545ABF10169B2"),
            ease: ease(container),
        })),
        "HIDE / UNHIDE" => Some(Change::Hide {
            lots: Lots::new(&[
                container.number("HideWeight_65_DA1A4DAC44F3CC49A146239EA5BC19AD") as f32,
                container.number("UnhideWeight_66_2B19F8E7435F4540EA05C2A9C283D17C") as f32,
            ]),
            stays,
        }),
        "TOGGLE HIDE" => Some(Change::Toggle { stays }),
        "DESTROY" => Some(Change::Vanish),
        _ => None,
    }
}

/// Reads the places to which it moves, each with its turn and its size.
fn places(container: &Thing) -> Vec<Placement> {
    let list = |name| container.triples(name).into_iter();
    let turns = list("Rotations_86_526E963E4B905EA05E347DAA37A46ECC");
    let sizes = list("Scales_83_8E8FD2844124E81E70BCD5B61D6E3105");
    let places = list("Locations_84_DD51EB474C3F82414D3F6780FB8B71C3")
        .zip(turns)
        .zip(sizes);
    let places = places.map(|((place, [pitch, yaw, roll]), size)| Placement {
        position: Point::from(place),
        rotation: Rotation::from_degrees(roll, pitch, yaw),
        scale: Point::from(size),
    });
    places.collect()
}

/// Reads how evenly it moves (`EEasingFunc`).
fn ease(container: &Thing) -> Ease {
    let name = container.choice("EaseFunction_90_2D5510F048452ADD5BD7138EA3C37C57");
    if name == "Step" {
        let steps = container.whole("EaseSteps_96_C158E6104FB6C78492C9B881DFD32830");
        return Ease::Steps(f64::from(steps));
    }
    let power = container.number("EaseBlendExp_94_8FDEC6814784543D4603F8A11192C66D");
    let curve = curve(&name.to_ascii_uppercase(), power);
    curve.map_or(Ease::Even, Ease::Curved)
}
