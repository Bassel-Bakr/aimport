//! What the light of the game makes of a colour (docs/builder.md, "Photos").

#[cfg(test)]
mod tests;

use crate::KOVAAKS;
use contracts::draft::Light;
use geometry::maths::Maths;
use geometry::space::Point;

/// What was measured in pictures of the game.
pub(crate) const LIGHT: Light = Light {
    step: 5.0,
    shades: &[
        [0.150, 0.173, 0.172],
        [0.150, 0.173, 0.187],
        [0.150, 0.173, 0.200],
        [0.150, 0.173, 0.213],
        [0.150, 0.173, 0.224],
        [0.150, 0.173, 0.234],
        [0.150, 0.173, 0.243],
        [0.150, 0.173, 0.248],
        [0.150, 0.173, 0.254],
        [0.172, 0.199, 0.301],
        [0.262, 0.316, 0.459],
        [0.417, 0.512, 0.689],
        [0.568, 0.656, 0.864],
        [0.758, 0.851, 1.081],
        [0.912, 1.028, 1.284],
        [1.139, 1.232, 1.498],
        [1.419, 1.466, 1.733],
        [1.661, 1.687, 1.961],
        [1.884, 1.860, 2.123],
        [2.069, 1.993, 2.205],
        [2.223, 2.120, 2.304],
        [2.344, 2.245, 2.461],
        [2.477, 2.381, 2.615],
        [2.643, 2.533, 2.742],
        [2.832, 2.696, 2.863],
        [3.042, 2.870, 2.976],
        [3.275, 3.057, 3.078],
        [3.529, 3.256, 3.168],
    ],
    mix: [
        [0.923, 0.060, 0.017],
        [0.024, 0.975, 0.001],
        [0.026, 0.011, 0.963],
    ],
    power: 1.431,
    top: 0.971,
};

/// Returns the direction in which a corner has to face so that the light has this angle.
pub(crate) fn way(angle: f64) -> Point {
    let (up, along) = (angle + KOVAAKS.map_light.down).to_radians().sine_cosine();
    Point::new(
        KOVAAKS.map_light.sun[0] * along,
        KOVAAKS.map_light.sun[1] * along,
        up,
    )
}

/// Returns the angle of the light at a corner that faces in a direction, if that is one towards the sun.
pub(crate) fn angle(way: Point) -> Option<f64> {
    let along = way.x * KOVAAKS.map_light.sun[0] + way.y * KOVAAKS.map_light.sun[1];
    let beside = way.x * KOVAAKS.map_light.sun[1] - way.y * KOVAAKS.map_light.sun[0];
    (beside.abs() < KOVAAKS.map_light.beside && along > -KOVAAKS.map_light.beside)
        .then(|| way.z.arctangent_over(along).to_degrees() - KOVAAKS.map_light.down)
}

/// Returns what somebody sees of a tint if the light has this angle.
pub(crate) fn seen(tint: [u8; 3], angle: f64) -> [u8; 3] {
    let last = LIGHT.shades.len() - 1;
    let place = (angle / LIGHT.step).clamp(0.0, last as f64);
    let low = place.floor() as usize;
    let [from, to] = [low, (low + 1).min(last)].map(|it| LIGHT.shades[it]);
    let share = place - place.floor();
    let lit = [0, 1, 2].map(|i| linear(tint[i]) * (from[i] + (to[i] - from[i]) * share));
    LIGHT.mix.map(|row| {
        let sum: f64 = row.iter().zip(lit).map(|(part, value)| part * value).sum();
        let strong = sum.power(LIGHT.power);
        written(LIGHT.top * strong / (strong + 1.0))
    })
}

/// Returns how much light a number of a colour stands for.
fn linear(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).power(2.4)
    }
}

/// Returns the number of a colour that stands for so much light.
fn written(light: f64) -> u8 {
    let value = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.power(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}
