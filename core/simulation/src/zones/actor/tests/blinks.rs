//! Tests for blinks, for the list in which these and all delays of a bot are, and for what a bot does as it appears (docs/app.md).

use super::*;
use crate::zones::acts::Ask;

/// The way of a blink among the delays of a bot.
const WAY: Delay = Delay::Burst(3);

/// Returns the settings of a bot that blinks at each hit along its way ahead, for as long as given.
fn blinking(way: f64, time: f64) -> Vec<(&'static str, f64)> {
    vec![
        ("blink.is_on", 1.0),
        ("blink.is_by_hit", 1.0),
        ("blink.chance", 1.0),
        ("blink.ahead.weight", 1.0),
        ("blink.way.min", way),
        ("blink.way.max", way),
        ("blink.time.min", time),
        ("blink.time.max", time),
    ]
}

/// Returns the bot of a run.
fn actor<'s, 'a>(stage: &'s mut Stage<'a, Turning>) -> &'s mut Actor<'a, Turning> {
    &mut stage.slots[0].bot.as_mut().expect("it lives").actor
}

/// Lets the frame of a run go on that begins at a moment, and returns when the next one begins.
fn pass(stage: &mut Stage<Turning>, now: f64) -> f64 {
    let until = now + stage.beat;
    stage.grow(now);
    stage.step(now, None, &mut ());
    stage.fill(until, &mut ());
    stage.open(until + stage.beat);
    until
}

/// Returns since when a bot waits for something.
fn since(actor: &Actor<Turning>, delay: Delay) -> Since {
    let place = DELAYED.iter().position(|other| *other == delay);
    actor.delayed()[place.expect("it is one of them")]
}

/// Returns where a body is after a part of a way, in the numbers of `MoveComponentTo` (0x142a1ccd1 to 0x142a1cd2e).
fn between(start: Point, end: Point, part: f32) -> [f64; 3] {
    let [start, end] = [start, end].map(|place| place.axes().map(|axis| axis as f32));
    from_fn(|axis| {
        let whole = (end[axis] - start[axis]) * part + start[axis];
        f64::from(if part < 1.0 { whole } else { end[axis] })
    })
}

/// With `OverrideActiveBlink?`, a blink that comes while another one moves the bot begins that way anew from where the bot is, with its whole time, and only the end of the last one lets the events answer
/// (AB_M_BOT 85370, 0x142a1a01b to 0x142a1a095). Without it, the first one goes on. All places have 32 bits.
#[test]
fn blinks_begin_the_way_of_the_last_one_anew() {
    for (rate, is_open) in RATES
        .into_iter()
        .flat_map(|rate| [0.0, 1.0].map(|is_open| (rate, is_open)))
    {
        let mut settings = blinking(300.0, 0.3);
        settings.push(("blink.is_open", is_open));
        let change = |manner: &mut Manner<Turning>| {
            manner.bursts = Some(Arc::new(BURSTS.bursts(&settings, 300.0)));
            manner.acts = act(Cue::Dash, Deed::Pace(always(0.0)));
        };
        staged((resting(), &map(&[])), rate, change, |stage, now| {
            let (mut now, again) = (now, (0.2 * rate) as usize);
            let (mut gone, mut way) = (0.0_f32, [Point::default(); 2]);
            for frame in 0.. {
                let bot = actor(stage);
                if frame == 0 || frame == again {
                    bot.hit(0.0, now);
                }
                if frame == 0 || frame == again && is_open != 0.0 {
                    (gone, way) = (0.0, bot.blink.expect("it blinks"));
                    assert!((way[1] - way[0]).length() - 298.0 < 1e-3, "{way:?}");
                    assert_eq!(way[0], bot.run.middle(), "{frame} at {rate}");
                }
                now = pass(stage, now);
                gone += (1.0 / rate) as f32;
                let part = if gone >= 0.3 { 1.0 } else { gone / 0.3 };
                let bot = actor(stage);
                let found = bot.run.middle().axes();
                let expected = between(way[0], way[1], part);
                let is_there = |(found, expected): (&f64, f64)| (found - expected).abs() < 1e-9;
                assert!(
                    found.iter().zip(expected).all(is_there),
                    "{frame} at {rate}: {found:?} {expected:?}"
                );
                assert_eq!(bot.acts.paced(), (gone >= 0.3).then_some(0.0));
                if gone >= 0.3 {
                    let first = if is_open == 0.0 { 0 } else { again };
                    assert!(frame - first >= (0.29 * rate) as usize, "{frame} at {rate}");
                    break;
                }
            }
        });
    }
}

/// A blink that begins after the death of its bot, because the same hit has let an event end its life, ends in the first frame of the next life. It does not move that any more, but the events answer
/// to it (AB_M_BOT 103860, 0x142a1a054, 0x142a1d144 to 0x142a1d165).
#[test]
fn blinks_after_a_death_end_in_the_next_life() {
    for (rate, blinks) in RATES
        .into_iter()
        .flat_map(|rate| [true, false].map(|blinks| (rate, blinks)))
    {
        let change = |manner: &mut Manner<Turning>| {
            if blinks {
                manner.bursts = Some(Arc::new(BURSTS.bursts(&blinking(300.0, 1e3), 300.0)));
            }
            let ends = act(Cue::Hit, Deed::Ask(Ask::Vanish, always(0.0)))[0];
            let answers = act(Cue::Dash, Deed::Pace(always(0.0)))[0];
            manner.acts = Arc::new([ends, answers]);
        };
        staged_again((resting(), &map(&[])), (rate, 0.1), change, |stage, now| {
            let (mut now, start) = (now, actor(stage).run.middle());
            let first = stage.slots[0].bot.as_ref().expect("it lives").number;
            stage.hit(0, first, 0.0, now);
            assert!(stage.slots[0].bot.is_none(), "the hit ends its life");
            let is_next = |stage: &Stage<Turning>| {
                let living = stage.slots[0].bot.as_ref();
                living.is_some_and(|living| living.number != first)
            };
            while !is_next(stage) {
                now = pass(stage, now);
            }
            pass(stage, now);
            let bot = actor(stage);
            assert_eq!(bot.acts.paced(), blinks.then_some(0.0), "{rate}");
            assert_eq!(since(bot, WAY), None, "{rate}");
            let gone = bot.run.middle() - start;
            assert!(gone.x.hypotenuse(gone.y) < 1e-6, "{gone:?} at {rate}");
        });
    }
}

/// Each delay of a bot has the place in its list that it got as it began, and so has the way of a blink. So two that are over in the same frame come in that order (0x142a14cf0, 0x142a19e50 and
/// 0x142d60a50).
#[test]
fn delays_and_blinks_come_in_the_order_in_which_they_begin() {
    let mut count = 0;
    for (rate, is_first) in RATES
        .into_iter()
        .flat_map(|rate| [true, false].map(|is_first| (rate, is_first)))
    {
        let change = |manner: &mut Manner<Turning>| {
            manner.bursts = Some(Arc::new(BURSTS.bursts(&blinking(300.0, 0.05), 300.0)));
            manner.legs = walk(&striding(100.0, 100.0));
        };
        staged((strafer(), &map(&[])), rate, change, |stage, now| {
            let bot = actor(stage);
            bot.queue = Queue::default();
            for blinks in [is_first, !is_first] {
                if blinks {
                    bot.burst(Moment::Hit, bot.front(), now);
                } else {
                    bot.perform(Done::Turn(Axis::Aside), now);
                }
            }
            let ended = loop {
                bot.pass_dead_delays(Others::default());
                let ended: Vec<_> = bot.ended.iter().copied().flatten().collect();
                if !ended.is_empty() {
                    break ended;
                }
            };
            if let [one, other] = ended[..] {
                count += 1;
                let [first, last] = if is_first { [one, other] } else { [other, one] };
                assert_eq!(first, WAY, "{ended:?} at {rate}");
                assert!(matches!(last, Delay::Leg(_)), "{ended:?} at {rate}");
            }
        });
    }
    assert!(count >= 2, "they end together at some rates");
}

/// A bot that turns away from a side first does all that its new direction leads to, and only then begins the delay after which it can do that again (AB_M_BOT 6667 and 6681, 47113 and 47127). Here, that
/// is a pause of its flight, which joins the new direction.
#[test]
fn delays_after_a_turn_begin_after_all_that_it_leads_to() {
    let cools = [
        ("cools", 1.0),
        ("joins", 1.0),
        ("cooldown.min", 1.0),
        ("cooldown.max", 1.0),
    ];
    let change = |manner: &mut Manner<Turning>| {
        let ways = [
            ("up.weight", 1.0),
            ("down.weight", 1.0),
            ("alternates", 1.0),
            ("is_forced", 1.0),
            ("is_blind", 1.0),
            ("up.time.min", 0.5),
            ("up.time.max", 0.5),
            ("down.time.min", 0.5),
            ("down.time.max", 0.5),
            ("pauses", 1.0),
            ("pause.min", 0.5),
            ("pause.max", 0.5),
        ];
        let flight: Vec<_> = ways.into_iter().chain(cools).collect();
        manner.wings = Some(Arc::new(FLIGHT.wings(&flight)));
        let sides: Vec<_> = striding(100.0, 100.0).into_iter().chain(cools).collect();
        manner.legs = walk(&sides);
    };
    staged((strafer(), &map(&[])), 240.0, change, |stage, now| {
        let mut now = now;
        while actor(stage).wings.as_ref().map(Wings::direction) == Some(0.0) {
            now = pass(stage, now);
        }
        let bot = actor(stage);
        bot.perform(Done::Turn(Axis::Aside), now);
        let turns = (8..10).find_map(|number| since(bot, Delay::Leg(number)));
        let pause = since(bot, Delay::Wing(1));
        assert!(pause.is_some() && turns > pause, "{pause:?} {turns:?}");
    });
}

/// Whether a floor turns a blink around depends on the last look of the bot itself. So one that has been taken away from the floor since then still blinks up (`Get Blink End Location` 584 and 639 in
/// `AB_M_BOT`).
#[test]
fn blinks_know_the_floor_of_the_last_look() {
    let ends = [-45.0, 45.0].map(|tilt| {
        let mut settings = blinking(300.0, 0.1);
        settings.extend([
            ("blink.avoids_walls", 1.0),
            ("blink.tilts_first", 1.0),
            ("blink.tilt.min", tilt),
            ("blink.tilt.max", tilt),
        ]);
        let change = |manner: &mut Manner<Turning>| {
            manner.bursts = Some(Arc::new(BURSTS.bursts(&settings, 300.0)));
            let looks = [
                ("floor.range", 20.0),
                ("floor.sight", 20.0),
                ("ignores_surfaces", 1.0),
            ];
            manner.wings = Some(Arc::new(FLIGHT.wings(&looks)));
        };
        staged((resting(), &map(&[])), 240.0, change, |stage, now| {
            let now = pass(stage, now);
            let bot = actor(stage);
            bot.faced = Some([[0.0, 1.0], [-1.0, 0.0]]);
            let up = |bot: &mut Actor<Turning>, height: f64| {
                bot.run.climb.height += height;
                bot.hit(0.0, now);
                let [start, end] = bot.blink.expect("it blinks");
                end.z - start.z
            };
            let near = up(bot, 500.0);
            (bot.blink, bot.wings) = (None, None);
            bot.bursts.iter_mut().for_each(Bursts::die);
            bot.bursts = bot.manner.bursts.as_deref().cloned();
            [near, up(bot, 0.0)]
        })
    });
    assert!(ends.iter().all(|[near, _]| *near > 200.0), "{ends:?}");
    assert!(ends.iter().any(|[_, far]| *far < -200.0), "{ends:?}");
}

/// A blink without any way leads 2 cm along the first axis of the map, wherever the bot looks, because the game looks from the end of its way to the start, and a look from a place to itself leads there
/// (AB_M_BOT 84466 to 84646, 0x1431961c0, 0x1412984f0 and 0x14129c7e0).
#[test]
fn blinks_without_a_way_lead_along_an_axis() {
    let change = |manner: &mut Manner<Turning>| {
        manner.bursts = Some(Arc::new(BURSTS.bursts(&blinking(0.0, 0.1), 300.0)));
    };
    staged((resting(), &map(&[])), 240.0, change, |stage, now| {
        for front in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]] {
            let bot = actor(stage);
            bot.bursts = bot.manner.bursts.as_deref().cloned();
            bot.faced = Some([front, [-front[1], front[0]]]);
            bot.hit(0.0, now);
            let [start, end] = bot.blink.expect("it blinks");
            assert_eq!(end - start, Point::new(2.0, 0.0, 0.0), "{front:?}");
        }
    });
}

/// Returns a flight of a bot that turns away from a floor that is 50 cm away or less, with directions of 0.3 s.
fn grounded(others: &[(&str, f64)]) -> Option<Arc<Wings>> {
    let own = [
        ("up.weight", 1.0),
        ("down.weight", 1.0),
        ("up.time.min", 0.3),
        ("up.time.max", 0.3),
        ("down.time.min", 0.3),
        ("down.time.max", 0.3),
        ("floor.range", 50.0),
        ("floor.sight", 50.0),
    ];
    let all: Vec<_> = own.into_iter().chain(others.iter().copied()).collect();
    Some(Arc::new(FLIGHT.wings(&all)))
}

/// A bot looks for a floor and a ceiling as it appears, before it counts as alive (AB_M_BOT 73614, 52103, 53296, 48294, 102038, 1415 and 2736). So one that is close to the floor already flies up then, and
/// that delays nothing: its first direction to the side lasts as long as its settings say, although each new direction delays the others.
#[test]
fn new_bots_know_the_floor_at_once() {
    let cools = [
        ("cools", 1.0),
        ("cooldown.min", 0.35),
        ("cooldown.max", 0.35),
    ];
    for rate in RATES {
        let change = |manner: &mut Manner<Turning>| {
            manner.wings = grounded(&cools);
            let sides: Vec<_> = striding(0.3, 5.0).into_iter().chain(cools).collect();
            manner.legs = walk(&sides);
        };
        let (up, end) = staged((resting(), &map(&[])), rate, change, |stage, _| {
            let bot = actor(stage);
            let up = bot.wings.as_ref().map(Wings::direction);
            (up, bot.legs.as_ref().expect("it walks").ends()[0])
        });
        assert_eq!(up, Some(1.0), "{rate}");
        assert_eq!(end, lasting(0.3, 1.0 / rate), "{rate}");
    }
}

/// A bot that takes another movement profile looks for a floor and a ceiling at once, and not only with its next step (AB_M_BOT 3063, 73614 and 76240).
#[test]
fn new_profiles_look_for_the_floor_at_once() {
    let mut high = map(&[]);
    high.spawn_groups[0].areas[0].position.z = 1000.0;
    let mut bot = resting();
    bot.character.movement.gravity = 0.0;
    let change = |manner: &mut Manner<Turning>| {
        manner.wings = grounded(&[]);
        manner.legs = walk(&striding(5.0, 5.0));
    };
    staged((bot, &high), 240.0, change, |stage, now| {
        let bot = actor(stage);
        let up = |bot: &Actor<Turning>| bot.wings.as_ref().map(Wings::direction);
        assert_eq!(up(bot), Some(0.0));
        bot.change_legs(now);
        assert_eq!(up(bot), Some(0.0));
        bot.run.climb.height -= bot.run.middle().z - 60.0;
        bot.change_legs(now);
        assert_eq!(up(bot), Some(1.0));
    });
}

/// After a jump, the time until the next one begins with a delay of the next frame, and takes the place of one that a new movement profile has begun in the frame of the jump (AB_M_BOT 85963, 24791 and
/// 1067 to 1074). That time is the one in the air then.
#[test]
fn jumps_begin_their_timer_after_a_new_profile() {
    for rate in RATES {
        let change = |manner: &mut Manner<Turning>| {
            manner.hops = Some(Hops {
                pause: always(0.5),
                air_pause: always(0.2),
                chance: 1.0,
                speed: 500.0,
                most: 1,
                room: f64::NEG_INFINITY,
                restarts: true,
            });
        };
        staged((resting(), &map(&[])), rate, change, |stage, now| {
            let (mut now, born) = (now, now);
            while since(actor(stage), Delay::Hop(0)).is_none() {
                now = pass(stage, now);
            }
            let bot = actor(stage);
            assert_eq!(bot.hopper.due(), f64::INFINITY, "{rate}");
            bot.run.until = now - born;
            bot.run_timer(Timer::Profile, bot.front(), now - born);
            let swapped = now - born + lasting(0.5, 1.0 / rate);
            assert!((bot.hopper.due() - swapped).abs() < 1e-9, "{rate}");
            now = pass(stage, now);
            let begun = now - born + lasting(0.2, 1.0 / rate);
            let due = actor(stage).hopper.due();
            assert!(
                (due - begun).abs() < 1e-9,
                "{due} and not {begun} at {rate}"
            );
        });
    }
}
