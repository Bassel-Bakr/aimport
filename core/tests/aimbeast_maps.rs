//! Checks that everything in a map keeps its shape, place and turn when it is
//! built from the blocks of Aimbeast. The shapes are described a second time
//! here.

use aimbeast::file::format::{Container, SaveObject};
use aimbeast::file::schema::MAP;
use aimbeast_map::{Block, Vector, blocks, check, turn};
use contracts::report::Report;
use contracts::scenario::map::{Map, Spawn};
use contracts::scenario::{Bots, Scenario, Sourced};
use contracts::trainer::find_nothing;
use contracts::{Effort, NewScenario};
use convert::{convert, find};
use geometry::maths::Maths;
use geometry::solid::{Shape, Solid, Surface};
use geometry::space::{Point, Rotation};

mod aimbeast_map;

/// Largest distance from the surface of a shape, compared to its size, at which
/// a round side may be flat.
const ROUGH: f64 = 0.03;

/// The same for a round wall of flat boxes that is longer than wide.
const ROUGHER: f64 = 0.08;

/// Largest distance in centimetres between the middle of a body and the place
/// where it must not pass a wall.
const BODY: f64 = 24.0;

/// Length in steps of half a centimetre that is longer than the test solids.
const LONGEST: u32 = 1000;

/// Tells how deep a point is in a shape with the size 1, and is negative outside.
type Depth = fn(Vector) -> f64;

/// Returns a body with the same outline at both ends.
fn prism(corners: &[[f64; 2]], place: fn(f64, f64, f64) -> Point) -> Shape {
    let ends = [-0.5, 0.5].into_iter();
    let corners = ends.flat_map(|end| corners.iter().map(move |[a, b]| place(*a, *b, end)));
    Shape::Convex(corners.collect())
}

/// Returns a box that is only known by its corners.
fn corners() -> Shape {
    let corners = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
    prism(&corners, Point::new)
}

/// Returns a ramp that rises to the back.
fn ramp() -> Shape {
    let corners = [[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5]];
    prism(&corners, |x, z, y| Point::new(x, y, z))
}

/// Returns a pillar whose base is a trapezoid.
fn trapezoid() -> Shape {
    let corners = [[-0.5, -0.5], [0.5, -0.5], [0.2, 0.5], [-0.3, 0.5]];
    prism(&corners, Point::new)
}

/// Returns a pillar with six sides, two of which are exactly opposite to each other.
fn hexagon() -> Shape {
    let sides = [
        [-0.5, 0.0],
        [-0.25, -0.5],
        [0.25, -0.5],
        [0.5, 0.0],
        [0.25, 0.5],
        [-0.25, 0.5],
    ];
    prism(&sides, Point::new)
}

/// Corners of a pyramid with three sides, whose top is not above its middle.
const PYRAMID: [Vector; 4] = [
    [-0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5],
    [-0.5, 0.5, -0.5],
    [-0.2, -0.3, 0.5],
];

/// Returns the pyramid, which no block can fill.
fn pyramid() -> Shape {
    Shape::Convex(PYRAMID.map(Point::from).to_vec())
}

/// Tells how deep a point is in the pyramid.
fn pyramid_depth(point: Vector) -> f64 {
    let [a, b, c, d] = PYRAMID.map(Point::from);
    let sides = [(a, b, c, d), (a, b, d, c), (a, c, d, b), (b, c, d, a)];
    let depths = sides.map(|(a, b, c, other)| {
        let normal = (b - a).cross(c - a).unit();
        (Point::from(point) - a).dot(normal) * (other - a).dot(normal).signum()
    });
    depths.into_iter().fold(f64::INFINITY, f64::min)
}

/// Returns the smallest number.
fn least<const COUNT: usize>(numbers: [f64; COUNT]) -> f64 {
    numbers.into_iter().fold(f64::INFINITY, f64::min)
}

/// Lists all shapes with their depths.
fn shapes() -> Vec<(Shape, Depth)> {
    vec![
        (Shape::Box, |p| least(p.map(|axis| 0.5 - axis.abs()))),
        (corners(), |p| least(p.map(|axis| 0.5 - axis.abs()))),
        (Shape::Cylinder, |[x, y, z]| {
            least([0.5 - x.hypotenuse(y), 0.5 - z.abs()])
        }),
        (Shape::Tube(0.5), |[x, y, z]| {
            least([0.5 - x.hypotenuse(y), x.hypotenuse(y) - 0.25, 0.5 - z.abs()])
        }),
        (Shape::Tube(0.8), |[x, y, z]| {
            least([0.5 - x.hypotenuse(y), x.hypotenuse(y) - 0.4, 0.5 - z.abs()])
        }),
        (Shape::Cone, |[x, y, z]| {
            least([(0.5 - z) / 2.0 - x.hypotenuse(y), z + 0.5])
        }),
        (Shape::Ball, |[x, y, z]| 0.5 - x.hypotenuse(y).hypotenuse(z)),
        (Shape::Quarter, |[x, y, z]| {
            let radius = (x + 0.5).hypotenuse(y + 0.5);
            least([1.0 - radius, x + 0.5, y + 0.5, 0.5 - z.abs()])
        }),
        (Shape::Cove, |[x, y, z]| {
            let radius = (0.5 - x).hypotenuse(0.5 - y);
            least([radius - 1.0, x + 0.5, y + 0.5, 0.5 - z.abs()])
        }),
        (ramp(), |[x, y, z]| {
            least([-(x + z) / 2.0, x + 0.5, z + 0.5, 0.5 - y.abs()])
        }),
        (trapezoid(), |[x, y, z]| {
            let [left, right] = [x + 0.5 - 0.2 * (y + 0.5), 0.5 - x - 0.3 * (y + 0.5)];
            least([left, right, 0.5 - y.abs(), 0.5 - z.abs()])
        }),
        (hexagon(), |[x, y, z]| {
            let slope = (1.0 - 2.0 * x.abs() - y.abs()) / 5.0_f64.sqrt();
            least([slope, 0.5 - y.abs(), 0.5 - z.abs()])
        }),
        (pyramid(), pyramid_depth),
    ]
}

/// Builds a solid that has another size in each direction and is turned about
/// each axis.
fn solid(shape: Shape, surface: Surface) -> Solid {
    Solid {
        shape,
        position: Point::new(1000.0, -500.0, 300.0),
        rotation: Rotation::from_degrees(20.0, 30.0, 40.0),
        size: Point::new(400.0, 240.0, 160.0),
        surface,
    }
}

/// Decodes the map of a new scenario, which must follow all rules.
fn decode(new: &NewScenario) -> SaveObject {
    let mut parts = new.parts.iter();
    let part = parts.find(|part| part.extension == MAP.extension);
    let file = Container::read(&part.expect("there is a map").content);
    let map = SaveObject::decode(&file.expect("the map is valid").payload, &MAP);
    let map = map.expect("the map is valid");
    check(&map, &[1]).expect("the map follows the rules");
    map
}

/// Asserts that the player has room and ground. A check only returns the numbers
/// of blocks then.
#[track_caller]
fn assert_room(map: &SaveObject) {
    assert_eq!(check(map, &[1]).map(|found| found.len()), Ok(2));
}

/// Writes a map with one solid, and returns its blocks.
fn build(solid: Solid) -> Vec<Block> {
    let mut bots = Bots::default();
    bots.add("Bot", 1.0, 0);
    let far = Point::new(0.0, 0.0, 9000.0);
    let map = Map {
        solids: vec![solid],
        player_spawns: vec![Spawn {
            position: far,
            ..Spawn::default()
        }],
        spawn_groups: Vec::new(),
        ..Map::default()
    };
    let scenario = Scenario {
        name: Sourced::unsourced("Scenario".to_owned()),
        character: Sourced::unsourced("Character".to_owned()),
        map: Sourced::unsourced("Map".to_owned()),
        geometry: Some(Sourced::unsourced(map)),
        bots: Sourced::unsourced(bots),
        ..Scenario::default()
    };
    let game = find("scen").expect("the game is known");
    let new = game.write(&scenario, Effort::Quick.into(), &mut Report::default());
    let map = decode(&new.expect("the scenario can be written"));
    assert_room(&map);
    let [walls, invisible] = ["Objects", "InvisibleWalls"].map(|name| blocks(&map, name));
    let mut found = walls.expect("the blocks are valid");
    found.extend(invisible.expect("the blocks are valid"));
    found
}

/// Tells whether any block is at a point.
fn is_solid(blocks: &[Block], point: Point) -> bool {
    blocks.iter().any(|block| block.contains(point.axes()))
}

/// Lists points in and around a shape with the size 1.
fn grid() -> impl Iterator<Item = Vector> {
    let axis = |index: i32| f64::from(index % 25 - 12) * 0.053 + 0.007;
    (0..25 * 25 * 25).map(move |index| [axis(index), axis(index / 25), axis(index / 625)])
}

/// Tells whether only the sides of a solid are built.
fn is_hollow(shape: &Shape, surface: Surface) -> bool {
    let is_boxes = matches!(shape, Shape::Box | Shape::Tube(_)) || *shape == corners();
    *shape == pyramid() || (surface == Surface::CharacterClip && !is_boxes)
}

/// Blocks with the same shape are used where the game has them, and others are
/// cut into triangles. Invisible ones only consist of boxes.
#[test]
fn shapes_are_filled() {
    for surface in [Surface::Wall, Surface::CharacterClip] {
        for (shape, depth) in shapes() {
            if is_hollow(&shape, surface) {
                continue;
            }
            let is_rough = surface != Surface::Wall && matches!(shape, Shape::Tube(_));
            let rough = if is_rough { ROUGHER } else { ROUGH };
            let solid = solid(shape, surface);
            let blocks = build(solid.clone());
            for point in grid().filter(|point| depth(*point).abs() > rough) {
                let found = is_solid(&blocks, solid.place(Point::from(point)));
                assert_eq!(found, depth(point) > 0.0, "{:?} {point:?}", solid.shape);
            }
        }
    }
}

/// Lists directions all around a point.
fn directions() -> impl Iterator<Item = Point> {
    let axis = |index: i32| f64::from(index % 7 - 3) + 0.13;
    let all = (0..7 * 7 * 7).map(move |index| [axis(index), axis(index / 7), axis(index / 49)]);
    all.map(|axes| Point::from(axes).unit())
}

/// Tells whether a block is in this direction from a point in the test solid.
fn is_closed(blocks: &[Block], start: Point, way: Point) -> bool {
    let mut steps = (0..LONGEST).map(|step| start + way * (f64::from(step) / 2.0));
    steps.any(|point| is_solid(blocks, point))
}

/// Shapes without a block of their own are hollow, but nothing gets through their
/// sides and nothing is outside of them. Only the plates of a cove fill it, because it is thin at
/// its ends.
#[test]
fn shells_are_closed() {
    for surface in [Surface::Wall, Surface::CharacterClip] {
        for (shape, depth) in shapes() {
            if !is_hollow(&shape, surface) {
                continue;
            }
            let start = if shape == Shape::Cove {
                Point::new(-0.4, -0.4, 0.0)
            } else {
                Point::new(-0.2, -0.2, -0.3)
            };
            let solid = solid(shape, surface);
            let blocks = build(solid.clone());
            let name = format!("{surface:?} {:?}", solid.shape);
            for point in grid().filter(|point| depth(*point) < -ROUGH) {
                let found = is_solid(&blocks, solid.place(Point::from(point)));
                assert!(!found, "{name} is at {point:?}");
            }
            let start = solid.place(start);
            let is_thin = solid.shape == Shape::Cove;
            assert!(is_thin || !is_solid(&blocks, start), "{name} is full");
            for way in directions() {
                let side = way.cross(Point::new(0.1, 0.2, 1.0)).unit();
                let sides = [side, way.cross(side)];
                let near = [0.0, -BODY, BODY].into_iter().flat_map(|one| {
                    [0.0, -BODY, BODY].map(|other| start + sides[0] * one + sides[1] * other)
                });
                let count = if surface == Surface::Wall { 1 } else { 9 };
                let is_closed = near.take(count).any(|start| is_closed(&blocks, start, way));
                assert!(is_closed, "{name} is open at {way:?}");
            }
        }
    }
}

/// A large invisible cone has no hole at its tip, where somebody can stand on it. The steps there
/// are so low that everybody can climb them, and nothing is above the cone.
#[test]
fn large_cones_have_a_tip() {
    let cone = Solid {
        rotation: Rotation::default(),
        size: Point::new(3000.0, 3000.0, 300.0),
        ..solid(Shape::Cone, Surface::CharacterClip)
    };
    let blocks = build(cone.clone());
    let tip = cone.position + Point::new(0.0, 0.0, 150.0);
    for (x, y) in (-15..=15).flat_map(|x| (-15..=15).map(move |y| (x, y))) {
        let [x, y] = [x, y].map(|step| f64::from(step) * 10.0 + 0.3);
        let drop = x.hypotenuse(y) * 300.0 / 1500.0;
        let is_found = |below: f64| is_solid(&blocks, tip + Point::new(x, y, -drop - below));
        assert!(!is_found(-0.5), "something is above {x}, {y}");
        let mut depths = (0..90).map(|step| f64::from(step) / 2.0);
        let depth = depths.find(|depth| is_found(*depth));
        let least = if x.hypotenuse(y) < 1.0 { 3.0 } else { 45.0 };
        assert!(
            depth.is_some_and(|depth| depth < least),
            "{x}, {y}: {depth:?}"
        );
    }
}

/// Converts a KovaaKs scenario with this map, and returns the map. All bodies are 230 cm high,
/// and their middle is as far above their spawn point.
fn convert_map(name: &str, settings: &str, map: &str) -> SaveObject {
    let file = format!(
        "PlayerProfile=Me\nAddedBots=Bot.bot\nPlayerTeam=1\nBotTeams=2\nMapName={name}\n{settings}\n\
         [Character Profile]\nName=Me\nMainBBHasHead=false\nMaxSpeed=0\nGravity=0\n\
         CameraOffset=X=0.0 Y=0.0 Z=20.0\n\
         [Bot Profile]\nName=Bot\nCharacterProfile=Body\n\
         [Character Profile]\nName=Body\nMainBBHasHead=false\nGravity=0\nVerticalSpawnOffset=5\n\
         [Map Data]\n{map}"
    );
    let [source, target] = ["sce", "scen"].map(|game| find(game).expect("the game is known"));
    let result = convert(
        source,
        target,
        file.as_bytes(),
        "File",
        "File",
        &find_nothing,
        Effort::Quick,
    );
    decode(&result.expect("the scenario is valid").0)
}

/// Asserts which points of a map are in a block. The map is higher than in the source by a
/// distance, and the points are from the source.
#[track_caller]
fn assert_solid(map: &SaveObject, lift: f64, expected: &[(Vector, bool)]) {
    let blocks = blocks(map, "Objects").expect("the blocks are valid");
    for (point, expected) in expected {
        let found = is_solid(&blocks, Point::from(*point) + Point::new(0.0, 0.0, lift));
        assert_eq!(found, *expected, "{point:?}");
    }
}

/// Asserts where the only spawn point of a list is, and where a character looks
/// there.
#[track_caller]
fn assert_spawn(map: &SaveObject, name: &str, position: Vector, front: Vector) {
    let spawns = blocks(map, name).expect("the spawn points are valid");
    assert_eq!(spawns.len(), 1, "{name}");
    let is_near =
        |one: Vector, other: Vector| (Point::from(one) - Point::from(other)).length() < 0.01;
    let found = spawns[0].position;
    assert!(is_near(found, position), "{name} is at {found:?}");
    let found = turn(spawns[0].rotation, [1.0, 0.0, 0.0]);
    assert!(is_near(found, front), "{name} looks to {found:?}");
}

/// A JSON map keeps its axes, turns and scale. It is lifted by the thickness of its floor, whose
/// top is at 0 in the source.
#[test]
fn json_maps_are_converted() {
    let object = |fields: &str, location: &str, yaw: i32, scale: &str| {
        format!(
            r#"{{{fields},"location":"{location}","rotation":"0.0, 0.0, {yaw}.0","scale":"{scale}""#
        )
    };
    let brush = r#""type":"brush","name":"Default","mesh":"Cube""#;
    let spawn = r#""type":"gameObject","name":"SpawnPoint""#;
    let team = |team: u8| format!(r#","properties":[{{"name":"TeamMask","value":{team}}}]}}"#);
    let objects = [
        object(brush, "-500.0, -400.0, -10.0", 0, "20.0, 10.0, 0.1") + "}",
        object(brush, "100.0, 200.0, 0.0", 90, "3.0, 1.0, 2.0") + "}",
        object(spawn, "-200.0, 300.0, 150.0", 90, "0.2, 0.2, 0.2") + &team(1),
        object(spawn, "600.0, -100.0, 70.0", 180, "0.2, 0.2, 0.2") + &team(2),
    ];
    let map = format!(r#"{{"version":"1.0.0","objects":[{}]}}"#, objects.join(","));
    let map = convert_map("Map.json", "MapScale=2", &map);
    let expected = [
        ([100.0, 900.0, 200.0], true),
        ([10.0, 410.0, 390.0], true),
        ([100.0, 1100.0, 200.0], false),
        ([500.0, 500.0, 200.0], false),
        ([-100.0, 500.0, 200.0], false),
        ([2900.0, 1100.0, -10.0], true),
        ([2900.0, 1300.0, -10.0], false),
    ];
    let lift = 20.0;
    assert_room(&map);
    assert_solid(&map, lift, &expected);
    assert_spawn(
        &map,
        "PSpawnPoints",
        [-400.0, 600.0, lift + 475.0],
        [0.0, 1.0, 0.0],
    );
    assert_spawn(
        &map,
        "AISpawnPoints",
        [1200.0, -200.0, lift + 375.0],
        [-1.0, 0.0, 0.0],
    );
}

/// The tips of two invisible cones meet at the eyes of a player who floats. The new body is so tall
/// that it hangs into the lower one, which keeps its hole then. The base of that one is at -50, and
/// the lower ends of its thin sides are a bit below it, so the map is lifted a bit more.
#[test]
fn tips_leave_room_for_the_player() {
    let cone = |height: i32, roll: i32| {
        format!(
            r#"{{"type":"brush","name":"Clip","mesh":"Cone","location":"0.0, 0.0, {height}.0","rotation":"{roll}.0, 0.0, 0.0","scale":"30.0, 30.0, 3.0"}}"#
        )
    };
    let spawn = r#"{"type":"gameObject","name":"SpawnPoint","location":"0.0, 0.0, 0.0","rotation":"0.0, 0.0, 0.0","scale":"0.2, 0.2, 0.2"}"#;
    let objects = [cone(-50, 0), cone(550, 180), spawn.to_owned()];
    let map = format!(r#"{{"version":"1.0.0","objects":[{}]}}"#, objects.join(","));
    let map = convert_map("Map.json", "MapScale=1", &map);
    assert_room(&map);
    let free = [95.0, 175.0, 255.0].map(|height| ([0.0, 0.0, height], false));
    let lift = 52.0;
    assert_solid(&map, lift, &free);
    let eyes = [0.0, 0.0, lift + 175.0];
    assert_spawn(&map, "PSpawnPoints", eyes, [1.0, 0.0, 0.0]);
}

/// The axes of a Reflex map are in another order.
#[test]
fn reflex_maps_are_converted() {
    let map = "reflex map version 8\nglobal\n\tbrush\n\t\tvertices\n\
        \t\t\t0.0 0.0 0.0\n\t\t\t100.0 0.0 0.0\n\t\t\t100.0 50.0 0.0\n\
        \t\t\t0.0 0.0 300.0\n\t\t\t100.0 0.0 300.0\n\t\t\t100.0 50.0 300.0\n\
        \t\tfaces\n\t\t\t0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 wall\n\
        \tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position 10.0 400.0 600.0\n\
        \t\tVector3 angles 90.0 0.0 0.0\n\t\tBool8 teamB 0\n\
        \tentity\n\t\ttype PlayerSpawn\n\t\tVector3 position -30.0 200.0 700.0\n\
        \t\tBool8 teamA 0\n";
    let map = convert_map("Map.map", "", map);
    let expected = [
        ([250.0, 80.0, 30.0], true),
        ([250.0, 80.0, 45.0], false),
        ([250.0, 20.0, 30.0], false),
        ([80.0, 250.0, 10.0], false),
    ];
    assert_solid(&map, 0.0, &expected);
    assert_spawn(&map, "PSpawnPoints", [600.0, 10.0, 575.0], [0.0, 1.0, 0.0]);
    assert_spawn(
        &map,
        "AISpawnPoints",
        [700.0, -30.0, 435.0],
        [1.0, 0.0, 0.0],
    );
}

/// Numbers that no real map has still give a file that the game can read.
#[test]
fn odd_numbers_are_harmless() {
    let numbers = ["0.0", "1e-30", "0.001", "1e7", "3e38"];
    let meshes = ["Cube", "Tube", "Cone", "Concave", "Ramp", "Sphere", "Dome"];
    for (index, number) in numbers.iter().enumerate() {
        let other = numbers[(index + 2) % numbers.len()];
        let place = |kind: &str| {
            format!(
                r#"{{{kind},"location":"{number}, 0.0, -{other}","rotation":"{other}, 9.0, 8.0",
                "scale":"{number}, 1.0, {other}"}}"#
            )
        };
        let brushes = ["Default", "Clip"].iter().flat_map(|name| {
            meshes.map(|mesh| {
                place(&format!(
                    r#""type":"brush","name":"{name}","mesh":"{mesh}""#
                ))
            })
        });
        let volume = place(r#""type":"gameObject","name":"SpawnVolume""#);
        let objects: Vec<_> = brushes.chain([volume]).collect();
        let json = format!(r#"{{"version":"1.0.0","objects":[{}]}}"#, objects.join(","));
        let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|corner| {
            let axis = |bit: usize| {
                if corner >> bit & 1 == 0 {
                    number
                } else {
                    other
                }
            };
            format!("{} {} {}\n", axis(0), axis(1), axis(2))
        });
        let faces = "0.0 0.0 1.0 1.0 0.0 0 1 2 0x00000000 wall\n";
        let reflex = format!(
            "reflex map version 8\nglobal\nbrush\nvertices\n{}faces\n{faces}",
            corners.concat()
        );
        for scale in ["1e-30", "1", "3e38"] {
            let settings = format!("MapScale={scale}");
            for map in [&json, &reflex] {
                let map = convert_map("Map", &settings, map);
                assert!(blocks(&map, "AISpawnPoints").is_ok_and(|points| !points.is_empty()));
            }
        }
    }
}
