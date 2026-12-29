//! The shapes of the blocks of both games, from the size and origin of their meshes. Round ones
//! have flat sides.

use geometry::maths::Maths;
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::LazyLock;

use constants::Numbers;
use geometry::forms::{Form, Forms};

use super::space::{Body, Turn, Vector, add, sub, times};

/// Number of the flat sides of a circle.
const CIRCLE: usize = 16;

/// Number of the flat sides of a quarter of a circle.
const ARC: usize = 8;

/// Width in centimetres of the frame around a hole and of the rim of a platform.
const RIM: f64 = 25.0;

/// Convex bodies that are a shape together.
type Shape = Vec<Body>;

/// Corners of convex bodies that are a shape together.
type Corners = Vec<Vec<Vector>>;

/// Box from the lowest to the highest corner.
type Bounds = [Vector; 2];

/// Directions that the axes of a shape get, as indices of axes.
type Axes = [usize; 3];

/// Axes that stay as they are.
const UPRIGHT: Axes = [0, 1, 2];

/// Box from 0 to 1.
const UNIT: Bounds = [[0.0; 3], [1.0; 3]];

/// Corners of a box.
fn cube([low, high]: Bounds) -> Corners {
    let corners = (0..8).map(|index| {
        [0, 1, 2].map(|axis| {
            if index >> axis & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        })
    });
    vec![corners.collect()]
}

/// Corners of a body with the same outline everywhere along an axis. The outline has the other two
/// axes in their order.
fn prism(axis: usize, ends: [f64; 2], outline: &[[f64; 2]]) -> Corners {
    let corners = outline.iter().flat_map(|[one, other]| {
        ends.map(|end| {
            let mut corner = vec![*one, *other];
            corner.insert(axis, end);
            [corner[0], corner[1], corner[2]]
        })
    });
    vec![corners.collect()]
}

/// Returns a point of a circle of radius 0.5.
fn rim(side: usize) -> [f64; 2] {
    let (sin, cos) = (TAU * side as f64 / CIRCLE as f64).sine_cosine();
    [cos / 2.0, sin / 2.0]
}

/// Returns a point of the first quarter of a circle of radius 1.
fn arc(side: usize) -> [f64; 2] {
    let (sin, cos) = (FRAC_PI_2 * side as f64 / ARC as f64).sine_cosine();
    [cos, sin]
}

/// Height of shapes that fill the box from -0.5 to 0.5.
const HEIGHT: [f64; 2] = [-0.5, 0.5];

/// A pillar that fills the box from -0.5 to 0.5.
fn pillar() -> Corners {
    prism(2, HEIGHT, &(0..CIRCLE).map(rim).collect::<Vec<_>>())
}

/// A cone that fills the same box.
fn cone() -> Corners {
    let base = (0..CIRCLE).map(rim).map(|[x, y]| [x, y, -0.5]);
    vec![base.chain([[0.0, 0.0, 0.5]]).collect()]
}

/// A round wall that fills the same box, of which a share of the width is empty.
fn tube(hole: f64) -> Corners {
    let parts = (0..CIRCLE).flat_map(|side| {
        let [one, next] = [side, side + 1].map(rim);
        let [inner, last] = [one, next].map(|corner| corner.map(|part| part * hole));
        prism(2, HEIGHT, &[one, next, last, inner])
    });
    parts.collect()
}

/// A quarter of a pillar that fills the same box, with its axis at the lowest corner.
fn quarter() -> Corners {
    let arc = (0..=ARC)
        .map(arc)
        .map(|corner| corner.map(|part| part - 0.5));
    let outline: Vec<_> = arc.chain([[-0.5; 2]]).collect();
    prism(2, HEIGHT, &outline)
}

/// What a quarter of a pillar leaves of the same box, with its axis at the highest corner.
fn cove() -> Corners {
    let parts = (0..ARC).flat_map(|side| {
        let [one, next] = [side, side + 1].map(|side| arc(side).map(|part| 0.5 - part));
        prism(2, HEIGHT, &[[-0.5; 2], one, next])
    });
    parts.collect()
}

/// Returns the corners at a height step of a half ball of radius 1 around 0, from one side of the circle to another.
fn ring(step: usize, from: usize, to: usize) -> impl Iterator<Item = Vector> {
    let [radius, height] = arc(step);
    let corners = (from..=to).map(rim);
    corners.map(move |[x, y]| [2.0 * radius * x, 2.0 * radius * y, height])
}

/// Some sides of a half ball of radius 1 on its flat side, of which a share is empty.
fn dome(hole: f64, sides: usize) -> Corners {
    let parts = (0..ARC).flat_map(|step| (0..sides).map(move |side| (step, side)));
    let part = |(step, side)| {
        let outside: Vec<_> = [step, step + 1]
            .into_iter()
            .flat_map(|step| ring(step, side, side + 1))
            .collect();
        let inside = outside.iter().map(|corner| times(*corner, hole));
        inside.chain(outside.iter().copied()).collect()
    };
    parts.map(part).collect()
}

/// Puts a shape from the box between -0.5 and 0.5 into another box, with other axes.
fn fit(shape: &Corners, [low, high]: Bounds, axes: Axes) -> Corners {
    let size = sub(high, low);
    let middle = times(add(low, high), 0.5);
    let place = |corner: &Vector| {
        let mut turned = [0.0; 3];
        for (part, axis) in corner.iter().zip(axes) {
            turned[axis] = *part;
        }
        add([0, 1, 2].map(|axis| turned[axis] * size[axis]), middle)
    };
    let bodies = shape.iter();
    bodies
        .map(|body| body.iter().map(place).collect())
        .collect()
}

/// Puts a round shape around the axis up, with a radius and between two heights.
fn round(shape: &Corners, radius: f64, [low, high]: [f64; 2]) -> Corners {
    let bounds = [[-radius, -radius, low], [radius, radius, high]];
    fit(shape, bounds, UPRIGHT)
}

/// Builds the bodies of a shape.
fn bodies(corners: &Corners) -> Shape {
    let bodies = corners.iter().map(|corners| Body::around(corners));
    let bodies: Option<_> = bodies.collect();
    bodies.expect("no shape is flat")
}

/// Builds a ball of a radius whose middle is at a height.
fn ball(radius: f64, scale: f64, height: f64) -> Body {
    let size = [2.0 * radius, 2.0 * radius, 2.0 * radius * scale];
    Body::ball().placed(size, &Turn::NONE, [0.0, 0.0, height])
}

/// Share of a dome of KovaaKs that is empty.
const DOME: f64 = 0.9;

/// Steps of the stairs in KovaaKs.
const STEPS: usize = 6;

/// Builds stairs from the corners of each step, which get where it starts and ends.
fn stairs(step: impl Fn(f64, f64) -> Corners) -> Corners {
    let share = |index: usize| index as f64 / STEPS as f64;
    let steps = (0..STEPS).flat_map(|index| step(share(index), share(index + 1)));
    steps.collect()
}

/// Corners of every mesh of KovaaKs with flat sides, for a brush of size 1.
fn flat_meshes() -> Vec<(&'static str, Corners)> {
    let ramp = |outline: &[[f64; 2]]| prism(0, [0.0, 1.0], outline);
    let wedge = |outline: &[[f64; 2]]| prism(2, [0.0, 1.0], outline);
    let e = [
        [0., 0., 0.],
        [0., 0., 1.],
        [0., 1., 0.],
        [1., 0., 0.],
        [1., 1., 0.],
    ];
    let square = |half: f64, z: f64| {
        [
            [-half, -half, z],
            [half, -half, z],
            [-half, half, z],
            [half, half, z],
        ]
    };
    vec![
        ("Cube", cube(UNIT)),
        ("Ramp", ramp(&[[0., 0.], [0., 1.], [1., 0.]])),
        ("HalfRamp", ramp(&[[0., 0.], [0., 1.], [0.5, 1.], [1., 0.]])),
        (
            "DiagonalRamp",
            ramp(&[[0., 1.], [0.5, 0.], [0.5, 1.], [1., 0.]]),
        ),
        (
            "DoubleRamp",
            prism(1, [0.0, 1.0], &[[-0.5, 0.], [0.5, 0.], [0., 1.]]),
        ),
        (
            "Trim",
            ramp(&[[0., 0.], [0.5, 0.], [0.5, 0.25], [0.25, 0.5], [0., 0.5]]),
        ),
        ("WedgeA", wedge(&[[-0.5, 0.], [0.5, 0.], [0., 1.]])),
        ("WedgeB", wedge(&[[0., 0.], [1., 0.], [0., 1.]])),
        (
            "WedgeC",
            vec![vec![
                [-0.5, 1., 0.],
                [0.5, 1., 0.],
                [0., 0., 0.],
                [0., 0., 1.],
            ]],
        ),
        (
            "WedgeD",
            vec![vec![[0., 0., 0.], [0., 0., 1.], [0., 1., 0.], [1., 1., 0.]]],
        ),
        ("WedgeE", vec![e.to_vec()]),
        ("CornerB", vec![e.to_vec()]),
        (
            "CornerA",
            vec![
                cube(UNIT)[0]
                    .iter()
                    .copied()
                    .filter(|it| *it != [1.0; 3])
                    .collect(),
            ],
        ),
        (
            "HalfDiagonalRamp",
            vec![vec![
                [0., 0., 1.],
                [0., 0.5, 1.],
                [0.5, 0., 1.],
                [0.5, 0.5, 0.],
                [0.5, 0.5, 1.],
                [0.5, 1., 0.],
                [1., 0.5, 0.],
                [1., 1., 0.],
            ]],
        ),
        (
            "QuadPyramid",
            vec![square(0.5, 0.0).into_iter().chain([[0., 0., 1.]]).collect()],
        ),
        (
            "TruncatedPyramid",
            vec![[square(0.5, 0.0), square(0.25, 1.0)].concat()],
        ),
        (
            "TriPyramid",
            vec![vec![
                [-0.668, 0., 0.],
                [0.332, -0.6, 0.],
                [0.332, 0.6, 0.],
                [0., 0., 1.],
            ]],
        ),
        (
            "StairsA",
            stairs(|from, to| cube([[0., from, from], [1., 1., to]])),
        ),
        (
            "StairsB",
            stairs(|from, to| ramp(&[[from, from], [from, to], [to, to]])),
        ),
    ]
}

/// Corners of every mesh of KovaaKs with round sides that is no ball, for a brush of size 1.
fn round_meshes() -> Vec<(&'static str, Corners)> {
    /// Axes of a round side that goes along the axis forward.
    const LYING: Axes = [1, 2, 0];
    let pipe = [[-0.125, 0., -0.125], [0.125, 0.5, 0.125]];
    vec![
        ("Cylinder", round(&pillar(), 0.5, [0.0, 1.0])),
        ("Tube", round(&tube(0.6), 0.5, [0.0, 1.0])),
        ("Torus", round(&tube(0.5), 0.5, [-0.125, 0.125])),
        ("Cone", round(&cone(), 0.5, [0.0, 1.0])),
        ("Pipe", fit(&pillar(), pipe, [2, 0, 1])),
        ("Concave", fit(&cove(), UNIT, UPRIGHT)),
        ("RampConcave", fit(&cove(), UNIT, LYING)),
        ("RampConvex", fit(&quarter(), UNIT, LYING)),
        (
            "StairsConvex",
            stairs(|from, to| {
                let rest = 1.0 - from;
                fit(&quarter(), [[0., 0., from], [rest, rest, to]], UPRIGHT)
            }),
        ),
        ("NarrowCapsule", round(&pillar(), 0.25, HEIGHT)),
        ("Dome", dome(DOME, CIRCLE)),
        ("Hemisphere", dome(0.0, CIRCLE)),
        ("QuarterHemisphere", dome(0.0, CIRCLE / 4)),
    ]
}

/// The meshes of KovaaKs, for a brush of size 1.
static MESHES: LazyLock<BTreeMap<&str, Shape>> = LazyLock::new(|| {
    let corners = flat_meshes().into_iter().chain(round_meshes());
    let mut shapes: BTreeMap<_, _> = corners
        .map(|(name, corners)| (name, bodies(&corners)))
        .collect();
    shapes.insert("Sphere", vec![ball(0.5, 1.0, 0.0)]);
    let mut capsule = bodies(&round(&pillar(), 0.5, [-0.25, 0.25]));
    capsule.extend([-0.25, 0.25].map(|height| ball(0.5, 0.5, height)));
    shapes.insert("WideCapsule", capsule);
    shapes
});

/// Returns the bodies of a mesh of KovaaKs, for a brush of size 1.
pub fn mesh(name: &str) -> Option<&'static [Body]> {
    MESHES.get(name).map(Vec::as_slice)
}

/// Lowest and highest corners of the boxes that are most like the meshes of the props, in centimetres.
/// These numbers were measured in the files of the game (docs/porting-followup.md, C-060). A name with
/// `stops` behind that of a prop is what stops something, if that is less than what is seen.
static MEASURED: Numbers<Forms> = Numbers::new("kovaaks/props");

/// The measured props and those with round sides, with a scale of 1.
static PROPS: LazyLock<BTreeMap<&str, Shape>> = LazyLock::new(|| {
    let boxes = MEASURED.iter().filter_map(|(name, forms)| {
        let boxes = forms.iter().map(measured);
        Some((name.as_str(), boxes.collect::<Option<Vec<_>>>()?.concat()))
    });
    let cone = bodies(&round(&cone(), 115.0, [0.0, 341.0]));
    let round = [
        ("Barrel", bodies(&round(&pillar(), 62.2, [0.0, 150.0]))),
        ("FrostingTreeA", cone.clone()),
        ("FrostingTreeB", cone),
    ];
    boxes.chain(round).collect()
});

/// Returns the bodies of a measured box, or nothing for another shape.
fn measured(form: &Form) -> Option<Shape> {
    let Form::Box([low, high]) = form else {
        return None;
    };
    let size = sub(*high, *low);
    let unit = bodies(&cube(UNIT)).into_iter();
    let placed = unit.map(|body| body.placed(size, &Turn::NONE, *low));
    Some(placed.collect())
}

/// Returns the bodies of a prop of KovaaKs that are seen, and those that stop something if they are
/// others.
pub fn prop(name: &str) -> Option<(&'static [Body], Option<&'static [Body]>)> {
    let find = |name: &str| PROPS.get(name).map(Vec::as_slice);
    Some((find(name)?, find(&format!("{name} stops"))))
}

/// Returns the bodies of water with a scale of 1.
pub fn water() -> Shape {
    bodies(&cube([[-100.0; 3], [100.0; 3]]))
}

/// Share of the width that is empty in the round wall of Aimbeast.
const HOLE: f64 = 0.75;

/// Share of the width that is empty in a ring around a platform of Aimbeast.
const RING: f64 = 0.875;

/// Box of a block whose origin is at its lowest corner in front and at its right.
fn corner_box([long, wide, high]: Vector) -> Bounds {
    [[0.0, -wide, 0.0], [long, 0.0, high]]
}

/// Corners of a square frame from one height to another.
fn frame(length: f64, [low, high]: [f64; 2]) -> Corners {
    let inner = length - RIM;
    let sides = [
        [[0.0, -length, low], [RIM, 0.0, high]],
        [[inner, -length, low], [length, 0.0, high]],
        [[RIM, -RIM, low], [inner, 0.0, high]],
        [[RIM, -length, low], [inner, -inner, high]],
    ];
    sides.into_iter().flat_map(cube).collect()
}

/// Corners of every block of Aimbeast that has one size only.
fn single_blocks() -> Vec<(&'static str, Corners)> {
    let corner = cube(corner_box([100.0; 3]));
    let boxed = |size| cube(corner_box(size));
    let angle = |length: f64, high| prism(2, [0.0, high], &[[0., 0.], [length, 0.], [0., -length]]);
    let cone = (0..=ARC)
        .map(arc)
        .map(|[cos, sin]| [100.0 * cos, -100.0 * sin, 0.0]);
    let cone = cone.chain([[0.0; 3], [0., 0., 100.]]).collect();
    let plate = round(&pillar(), 200.0, [0.0, 25.0]);
    let ring = |ends| round(&tube(RING), 200.0, ends);
    vec![
        ("SM_Cube_1x1", corner.clone()),
        ("Invisible_Block", corner.clone()),
        ("SM_Platform_4x4", boxed([400., 400., 100.])),
        (
            "SM_Platform_4x4_Border",
            [boxed([400., 400., 100.]), frame(400.0, [100.0, 125.0])].concat(),
        ),
        ("SM_Platform_2x2_H", frame(200.0, [0.0, 100.0])),
        ("SM_Wall_1x4", boxed([100., 100., 400.])),
        ("SM_Wall_2x4", boxed([100., 200., 400.])),
        ("SM_Wall_4x4", boxed([100., 400., 400.])),
        ("SM_Angle_1x1_A", angle(100.0, 100.0)),
        ("SM_Angle_2x2", angle(200.0, 100.0)),
        ("SM_Angle_4x4", angle(400.0, 100.0)),
        ("SM_Wall_Corner_1x4", angle(100.0, 400.0)),
        (
            "SM_Angle_1x1_B",
            prism(1, [-100.0, 0.0], &[[0., 0.], [100., 0.], [0., 100.]]),
        ),
        (
            "SM_Angle_1x1_C",
            vec![vec![
                [0., -100., 0.],
                [0.; 3],
                [0., 0., 100.],
                [100., 0., 0.],
            ]],
        ),
        ("SM_Angle_1x1_D", vec![cone]),
        (
            "SM_Angle_1x1_E",
            vec![
                corner[0]
                    .iter()
                    .copied()
                    .filter(|it| *it != [100., -100., 100.])
                    .collect(),
            ],
        ),
        ("SM_Cylinder_2x2", round(&pillar(), 100.0, [0.0, 100.0])),
        ("SM_Cylinder_4x4_A", round(&pillar(), 200.0, [0.0, 100.0])),
        (
            "SM_Cylinder_4x4_B",
            [round(&pillar(), 200.0, [0.0, 100.0]), ring([100.0, 125.0])].concat(),
        ),
        ("SM_Cylinder_4x4_C", [plate, ring([25.0, 125.0])].concat()),
        ("SM_Tube_2x2", round(&tube(HOLE), 100.0, [0.0, 100.0])),
        ("SM_Torus_2x2", round(&tube(0.6), 125.0, [-25.0, 25.0])),
    ]
}

/// Corners of the blocks of Aimbeast with round corners or a tip, for each length. The names of the largest round ones
/// are the other way round (docs/porting-profiles.md, section 3.3).
fn sized_blocks() -> Vec<(String, Corners)> {
    let mut found = Vec::new();
    let usual = ["R_Out", "R_In"];
    for (size, length, ends) in [
        ("2x2", 200.0, usual),
        ("4x4", 400.0, usual),
        ("8x8", 800.0, ["R_In", "R_Out"]),
    ] {
        for (end, shape) in ends.into_iter().zip([quarter(), cove()]) {
            let mirrored: Vec<Vec<Vector>> = shape
                .iter()
                .map(|body| body.iter().map(|[x, y, z]| [*y, -*x, *z]).collect())
                .collect();
            let corners = fit(&mirrored, corner_box([length, length, 100.0]), UPRIGHT);
            found.push((format!("SM_Platform_{size}_{end}"), corners));
        }
    }
    for (name, length) in [
        ("SM_Cube_1x1_P", 100.0),
        ("SM_Platform_2x2_P", 200.0),
        ("SM_Platform_4x4_P", 400.0),
    ] {
        let mut corners = cube(corner_box([length, length, 100.0]));
        corners[0].push([length / 2.0, -length / 2.0, 200.0]);
        found.push((name.to_owned(), corners));
    }
    found
}

/// The blocks of Aimbeast in centimetres.
static BLOCKS: LazyLock<BTreeMap<String, Shape>> = LazyLock::new(|| {
    let single = single_blocks().into_iter();
    let single = single.map(|(name, corners)| (name.to_owned(), corners));
    let mut shapes: BTreeMap<_, _> = single
        .chain(sized_blocks())
        .map(|(name, corners)| (name, bodies(&corners)))
        .collect();
    shapes.insert("SM_Sphere_2x2".to_owned(), vec![ball(100.0, 1.0, 0.0)]);
    shapes
});

/// Returns the bodies of a block of Aimbeast in centimetres.
pub fn block(name: &str) -> Option<&'static [Body]> {
    BLOCKS.get(name).map(Vec::as_slice)
}
