//! Tests for the real times of ways.

use super::*;
use contracts::scenario::BotKind;
use contracts::scenario::profiles::{Range, Renewal};
use simulation::samples::runner;

/// Returns a scenario with a bot that begins its ways of 3 to 5 s anew every 1 to 5 s, after a change of its pattern.
fn scenario(change: impl Fn(&mut Pattern)) -> Scenario {
    let time = Range::new(3.0, 5.0);
    let mut pattern = Pattern {
        weight: 1.0,
        time: Some(Range::new(1.0, 5.0)),
        sideways: Some(Swing {
            there: time,
            back: time,
            ..Swing::default()
        }),
        renewal: Some(Renewal {
            returns: [false; 2],
            at_spawn: false,
        }),
        ..Pattern::default()
    };
    change(&mut pattern);
    let bot = Bot {
        patterns: vec![Sourced::unsourced(pattern)],
        ..runner()
    };
    let mut scenario = Scenario::default();
    scenario.bots.value.kinds = vec![BotKind {
        name: "Bot".to_owned(),
        weight: 1.0,
        places: Vec::new(),
        profile: Some(Sourced::unsourced(bot)),
    }];
    scenario
}

/// Returns the pattern of the bot of a scenario with its real times.
fn settled(scenario: &Scenario) -> Sourced<Pattern> {
    let mut settled = settle(scenario).expect("its times begin anew");
    let bot = settled.bots.value.kinds[0].profile.as_mut();
    bot.expect("it has a profile").value.patterns.remove(0)
}

/// The ways of such a bot take about 16 s, at least 3 s, and the report says so.
#[test]
fn bots_get_the_real_times_of_their_ways() {
    let found = settled(&scenario(|_| {}));
    let there = found.value.sideways.expect("it moves").there;
    assert!((10.0..22.0).contains(&there.mean()), "{there:?}");
    assert!((2.9..3.5).contains(&there.min), "{there:?}");
    assert_eq!((found.value.renewal, found.value.time), (None, None));
    assert_eq!(found.caveats, [ANEW]);
}

/// Both parts of a movement along a slope keep the same times, also if nothing is left of the level one.
#[test]
fn slopes_keep_their_parts_together() {
    let found = settled(&scenario(|pattern| {
        pattern.upward = pattern.sideways;
        pattern.slope = Some(Half::Back);
    }));
    let [sideways, upward] = [found.value.sideways, found.value.upward];
    let [sideways, upward] = [sideways, upward].map(|swing| swing.expect("it moves"));
    assert_eq!([sideways.there, sideways.back], [upward.back, upward.there]);
    let found = settled(&scenario(|pattern| {
        pattern.upward = pattern.sideways.take();
        pattern.slope = Some(Half::There);
    }));
    let upward = found.value.upward.expect("it moves");
    assert!((10.0..22.0).contains(&upward.there.mean()), "{upward:?}");
    assert_eq!(found.value.sideways, None);
}

/// A scenario whose bots have their real times already stays as it is.
#[test]
fn others_stay_the_same() {
    assert_eq!(settle(&scenario(|pattern| pattern.renewal = None)), None);
}
