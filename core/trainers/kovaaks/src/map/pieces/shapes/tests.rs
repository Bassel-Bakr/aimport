//! Tests for shapes.

use super::*;
use crate::file::format::Map;
use crate::map::pieces::{objects, reflex};
use crate::map::write::show_map;
use crate::read::map as maps;
use contracts::draft::Change;

/// A map without objects.
fn empty() -> Map<'static> {
    Map::Json(show_map(&[]).into())
}

/// A square of 100 cm that is 500 cm ahead of the origin and faces it, with a colour.
fn square(colour: &str) -> Coat {
    let corners = [[-50.0, 0.0], [50.0, 0.0], [50.0, 100.0], [-50.0, 100.0]];
    Coat {
        colour: colour.to_owned(),
        corners: corners.map(|[y, z]| [500.0, y, z]).to_vec(),
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        light: Vec::new(),
    }
}

/// A shape is in the file where somebody put it, whatever the scale of the map is.
#[test]
fn shapes_keep_their_place() {
    for scale in [1.0, 2.5, 4.0] {
        let map = empty();
        let mut pieces = Pieces::read(&map, scale);
        assert_eq!(
            pieces.draw(&[square("ff8800"), square("0088ff")], Rotation::default()),
            Ok(())
        );
        let items = pieces.items();
        let [item] = &items[..] else {
            panic!("one item: {items:?}");
        };
        assert_eq!(item.kind, "block");
        let middle = item.middle.iter().zip([500.0, 0.0, 50.0]);
        assert!(
            middle
                .map(|(is, wanted)| (is - wanted).abs())
                .all(|it| it < 0.1),
            "{item:?}"
        );
        let text = pieces.text();
        let layout = maps::read_json(&text, scale);
        assert!(layout.left_out.is_empty(), "{:?}", layout.left_out);
        assert!(!layout.solids.is_empty());
    }
}

/// Each colour is a part of the mesh with a surface of its own. The triangles face the player as those of the game do:
/// (b − a) × (c − a) points away from who sees them.
#[test]
fn shapes_have_a_part_for_each_colour() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 2.0);
    assert_eq!(
        pieces.draw(&[square("ff8800"), square("0088ff")], Rotation::default()),
        Ok(())
    );
    let new: serde_json::Value = serde_json::from_str(&pieces.text()).expect("it is JSON");
    let brush = &new["objects"][0];
    let paints = brush["materialSets"].as_array().expect("a list");
    assert_eq!(paints.len(), 2);
    assert_ne!(paints[0], paints[1]);
    let section = &brush["procedural"][0];
    assert_eq!(section["vertices"][0]["normal"], "-1.0000, 0.0000, 0.0000");
    assert_eq!(
        section["vertices"][2]["location"],
        "0.0000, 50.0000, 50.0000"
    );
    assert_eq!(section["indices"], serde_json::json!([0, 1, 2, 0, 2, 3]));
}

/// The text of a mesh has few lines.
#[test]
fn shapes_are_written_in_few_lines() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    let before = pieces.text().lines().count();
    assert_eq!(
        pieces.draw(&[square("ff8800")], Rotation::default()),
        Ok(())
    );
    let lines = pieces.text().lines().count() - before;
    assert!(lines < 32, "{lines}");
}

/// Broken shapes and maps without meshes give a reason, and nothing changes.
#[test]
fn shapes_need_triangles_and_meshes() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    let broken = Coat {
        triangles: vec![[0, 1, 9]],
        ..square("ff8800")
    };
    assert_eq!(pieces.draw(&[broken], Rotation::default()), Err(EMPTY));
    assert_eq!(pieces.draw(&[], Rotation::default()), Err(EMPTY));
    assert_eq!(pieces.text(), map.text());
    let map = Map::Reflex("reflex map version 8\nglobal\n".into());
    assert_eq!(
        Pieces::read(&map, 1.0).draw(&[square("ff8800")], Rotation::default()),
        Err(NO_MESHES)
    );
}

/// New spawn points are like the first one of the bots, but somewhere else.
#[test]
fn spawn_points_take_over_the_first_one() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 2.0);
    assert_eq!(pieces.add("player", [0.0; 3], ["1", "2"]), Ok(()));
    assert_eq!(pieces.add("bots", [100.0, 0.0, 0.0], ["1", "2"]), Ok(()));
    pieces.all[1].text = pieces.all[1].text.replace("\"Weight\"", "\"Mark\"");
    let places = [[500.0, 20.0, 30.0], [500.0, -20.0, 30.0]];
    assert_eq!(pieces.spread(&places, ["1", "2"], false), Ok(()));
    let items = pieces.items();
    let middles: Vec<_> = items[2..].iter().map(|item| item.middle).collect();
    assert_eq!(middles, places);
    assert_eq!(pieces.text().matches("\"Mark\"").count(), 3);
}

/// A Reflex map can have more spawn points too, and one without any gets new ones.
#[test]
fn reflex_maps_get_spawn_points() {
    let map = Map::Reflex("reflex map version 8\nglobal\n".into());
    let mut pieces = Pieces::read(&map, 1.0);
    let places = [[500.0, 20.0, 30.0], [500.0, -20.0, 30.0]];
    assert_eq!(pieces.spread(&places, ["1", "2"], false), Ok(()));
    let middles: Vec<_> = pieces.items().iter().map(|item| item.middle).collect();
    assert_eq!(middles, places);
}

/// New spawn points can replace those of the same bots, until somebody takes them back. The player and other bots keep
/// theirs.
#[test]
fn spawn_points_replace_the_old_ones() {
    let map = empty();
    let mut pieces = Pieces::read(&map, 1.0);
    assert_eq!(pieces.add("player", [0.0; 3], ["1", "2"]), Ok(()));
    for x in [100.0, 200.0, 300.0, 400.0] {
        assert_eq!(pieces.add("bots", [x, 0.0, 0.0], ["1", "2"]), Ok(()));
    }
    let other = objects::reserve(&pieces.all[3].text, "other", 0b10).expect("it is for everybody");
    pieces.all[3].text = other;
    let shared = pieces.all[4].text.replace("\"value\": 2", "\"value\": 3");
    pieces.all[4].text = shared;
    let old = pieces.items();
    let xs = |pieces: &Pieces| -> Vec<f64> {
        let mut xs: Vec<_> = pieces.items().iter().map(|item| item.middle[0]).collect();
        xs.sort_by(f64::total_cmp);
        xs
    };
    pieces.change = Some(7);
    assert_eq!(
        pieces.spread(&[[900.0, 0.0, 50.0]], ["1", "2"], true),
        Ok(())
    );
    assert_eq!(xs(&pieces), [0.0, 300.0, 400.0, 900.0]);
    let bots = pieces
        .all
        .iter()
        .filter(|piece| objects::serves(&piece.text, 0b10));
    assert_eq!(bots.count(), 2);
    pieces.take_back(7);
    assert_eq!(xs(&pieces), [0.0, 100.0, 200.0, 300.0, 400.0]);
    assert_eq!(pieces.items().len(), old.len());
    assert!(serde_json::from_str::<serde_json::Value>(&pieces.text()).is_ok());
    assert!(pieces.spread(&[[900.0; 3]], ["2", "2"], true).is_err());
}

/// In a Reflex map, a spawn point that the player uses too stays for the player.
#[test]
fn reflex_maps_replace_spawn_points() {
    let spawn = "\tentity\r\n\t\ttype PlayerSpawn\r\n\t\tVector3 position 1.0 2.0 3.0\r\n";
    let own = format!("{spawn}\t\tBool8 teamA 0\r\n");
    let map = Map::Reflex(format!("reflex map version 8\r\nglobal\r\n{spawn}{own}{own}").into());
    let mut pieces = Pieces::read(&map, 1.0);
    assert_eq!(
        pieces.spread(&[[500.0, 0.0, 30.0]], ["1", "2"], true),
        Ok(())
    );
    let count = |team| {
        pieces
            .all
            .iter()
            .filter(|it| reflex::serves(&it.text, team))
            .count()
    };
    assert_eq!([count(0b01), count(0b10), pieces.items().len()], [2, 1, 2]);
}

/// The page sends shapes in this form.
#[test]
fn shapes_are_read_from_the_page() {
    let text =
        r#"{"do":"shape","coats":[{"colour":"ff8800","corners":[[1,2,3]],"triangles":[[0,0,0]]}]}"#;
    let change: Change = serde_json::from_str(text).expect("it is a change");
    assert!(
        matches!(change, Change::Shape { coats, place: None, note: None } if coats[0].colour == "ff8800")
    );
}

/// A flat shape with few corners is read as its triangles, not as a body around all of its corners: two squares far apart
/// leave the space between them free.
#[test]
fn small_shapes_keep_their_outline() {
    let far = Coat {
        corners: square("ff8800")
            .corners
            .iter()
            .map(|[x, y, z]| [*x, y + 400.0, *z])
            .collect(),
        ..square("ff8800")
    };
    let map = empty();
    let mut pieces = Pieces::read(&map, 2.0);
    assert_eq!(
        pieces.draw(&[square("ff8800"), far], Rotation::default()),
        Ok(())
    );
    let layout = maps::read_json(&pieces.text(), 2.0);
    assert!(layout.solids.len() >= 2, "{:?}", layout.solids);
    let middle = Point::new(250.0, 100.0, 25.0);
    let is_near = |place: Point| (place - middle).length() < 60.0;
    assert!(!layout.solids.iter().any(|solid| is_near(solid.position)));
}

/// The pictures show the mesh in its colours, and not the solids that stand for it, also if it has a thickness.
#[test]
fn shapes_are_seen_in_their_colours() {
    let thick = Coat {
        corners: [0.0, 10.0]
            .iter()
            .flat_map(|deep| {
                square("0088ff")
                    .corners
                    .into_iter()
                    .map(move |[x, y, z]| [x + deep, y, z])
            })
            .collect(),
        triangles: vec![[0, 1, 2], [0, 2, 3], [4, 6, 5], [4, 7, 6]],
        ..square("0088ff")
    };
    for coats in [
        vec![square("ff8800"), square("0088ff")],
        vec![square("ff8800"), thick],
    ] {
        let map = empty();
        let mut pieces = Pieces::read(&map, 2.0);
        assert_eq!(pieces.draw(&coats, Rotation::default()), Ok(()));
        let layout = maps::read_json(&pieces.text(), 2.0);
        let [look] = &layout.looks[..] else {
            panic!("one look: {:?}", layout.looks);
        };
        assert_eq!(look.solids, 0..layout.solids.len());
        let colours: Vec<_> = look.parts.iter().map(|part| part.colour).collect();
        assert_eq!(colours, [Some([0xff, 0x88, 0]), Some([0, 0x88, 0xff])]);
        let counts = look.parts.iter().map(|part| part.triangles.len());
        assert!(counts.eq(coats.iter().map(|coat| coat.triangles.len())));
        let corner = look.parts[0].triangles[0][0] * 2.0;
        assert!(
            (corner - Point::new(500.0, -50.0, 0.0)).length() < 0.1,
            "{corner:?}"
        );
    }
}

/// The light makes the shades of a photo, whatever its scale is and however somebody has turned it.
#[test]
fn shapes_keep_their_shades() {
    let lit = Coat {
        light: vec![60.0, 60.0, 90.0, 90.0],
        ..square("ff8800")
    };
    for turn in [[0.0; 3], [0.0, 0.0, 130.0], [20.0, 10.0, -40.0]] {
        let map = empty();
        let mut pieces = Pieces::read(&map, 2.0);
        let place = [[500.0, 0.0, 50.0], [0.0, 100.0, 100.0], turn];
        assert_eq!(
            pieces.shape(std::slice::from_ref(&lit), Some(place), None),
            Ok(())
        );
        let layout = maps::read_json(&pieces.text(), 2.0);
        let [look] = &layout.looks[..] else {
            panic!("one look: {:?}", layout.looks);
        };
        let colours: Vec<_> = look.parts.iter().map(|part| part.colour).collect();
        let shade = |angle| Some(light::seen([0xff, 0x88, 0], angle));
        assert_eq!(colours, [shade(70.5), shade(79.5)], "{turn:?}");
    }
}

/// A shape needs the light at each of its corners or at none.
#[test]
fn shapes_know_the_light_of_all_corners() {
    let map = empty();
    let half = Coat {
        light: vec![60.0],
        ..square("ff8800")
    };
    let mut pieces = Pieces::read(&map, 1.0);
    assert_eq!(pieces.draw(&[half], Rotation::default()), Err(EMPTY));
}
