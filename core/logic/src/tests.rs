//! Tests of the rules in files.

use crate::{Memory, Program};
use serde_json::{Value, from_value, json};

/// Reads a file with these parts.
fn read(inputs: Value, state: Value, rules: Value) -> Result<Program, String> {
    let file = json!({
        "inputs": inputs,
        "values": { "two": 2.0 },
        "state": state,
        "tells": ["done"],
        "rules": rules,
    });
    from_value(file).map_err(|error| error.to_string())
}

/// Runs a rule at a moment. Each random number is the next one of a list.
fn run(program: &Program, name: &str, memory: &mut Memory, now: f64, rolls: &mut Vec<f64>) {
    let rule = program.rule(name).expect("there is such a rule");
    program.run(rule, memory, now, &mut || rolls.pop().expect("one is left"));
}

/// Works out a value, with 5 as `five` and some random numbers, the last one first. It also returns how many were left.
fn value(text: &str, rolls: &[f64]) -> (f64, usize) {
    let steps = json!({ "work": [format!("out = {text}")] });
    let program = read(json!(["five"]), json!({ "out": 0.0 }), steps).expect("it is right");
    let mut memory = program.memory();
    memory.set(program.place("five").expect("it is there"), 5.0);
    let mut rolls = rolls.to_vec();
    run(&program, "work", &mut memory, 0.0, &mut rolls);
    let out = program.place("out").expect("it is there");
    (memory.get(out), rolls.len())
}

/// Tells why a file with one rule is wrong.
fn mistake(rules: Value) -> String {
    read(json!(["five"]), json!({ "out": 0.0 }), rules).expect_err("it is wrong")
}

/// Values follow the usual order.
#[test]
fn values_are_worked_out_in_order() {
    let sums = [
        ("1 + two * 3 - 4 / 2", 5.0),
        ("(1 + two) * 3", 9.0),
        ("-five + 8 - 1 - 1", 1.0),
        ("not five < 4 and two == 2", 1.0),
        ("five > 4 or 1 / 0 > 3", 1.0),
        ("0 and 1 or 2 >= 3", 0.0),
        ("clamp(five, 6, 9) + clamp(five, 1, 3)", 9.0),
        ("toward(five, 0, 2) + toward(five, 5.5, two)", 8.5),
        ("either(five != 5, 1, sign(-3) * max(4, min(9, 7)))", -7.0),
        ("floor(sqrt(17)) + abs(-0.5)", 4.5),
        ("random(3, 3)", 3.0),
        ("true + false", 1.0),
    ];
    for (text, wanted) in sums {
        assert_eq!(value(text, &[]).0, wanted, "{text}");
    }
}

/// A random number is only used up where its value matters.
#[test]
fn chances_are_only_drawn_if_they_matter() {
    assert_eq!(value("five < 4 and chance(1)", &[0.5]), (0.0, 1));
    assert_eq!(value("five > 4 and chance(0.4)", &[0.5]), (0.0, 0));
    assert_eq!(value("chance(0)", &[0.5]), (0.0, 1));
    assert_eq!(
        value("random(2, 4) + either(1, 0, chance(1))", &[0.25]),
        (2.5, 0)
    );
}

/// Rules run others, wait for their time, and tell what happened.
#[test]
fn rules_wait_for_each_other() {
    let rules = json!({
        "start": ["go count", { "wait": "two", "then": "end" }, { "wait": "0.5", "then": "count" }],
        "count": ["out = out + 1"],
        "end": ["tell done"],
        "frame": ["wake count end"],
        "break": ["stop end"],
    });
    let program = read(json!([]), json!({ "out": 0.0 }), rules).expect("it is right");
    let (out, done) = (program.place("out"), program.tell("done"));
    let [out, done] = [out, done].map(|it| it.expect("it is there"));
    let mut memory = program.memory();
    let mut seen = |name: &str, now: f64| {
        run(&program, name, &mut memory, now, &mut Vec::new());
        (memory.get(out), memory.has_told(done))
    };
    assert_eq!(seen("start", 1.0), (1.0, false));
    assert_eq!(seen("frame", 1.25), (1.0, false));
    assert_eq!(seen("frame", 1.5), (2.0, false));
    assert_eq!(seen("frame", 3.0), (2.0, true));
    assert_eq!(seen("frame", 4.0), (2.0, false));
    seen("start", 4.0);
    seen("break", 4.0);
    assert_eq!(seen("frame", 9.0), (4.0, false));
}

/// Rules whose time has come run in the order of their times, and those with the same time in the order of the file.
#[test]
fn earlier_rules_wake_first() {
    let rules = json!({
        "start": [
            { "wait": "1", "then": "one" },
            { "wait": "0.5", "then": "two" },
            { "wait": "1", "then": "three" },
        ],
        "one": ["out = out * 10 + 1"],
        "two": ["out = out * 10 + 2"],
        "three": ["out = out * 10 + 3"],
        "frame": ["wake three one two"],
    });
    let program = read(json!([]), json!({ "out": 0.0 }), rules).expect("it is right");
    let out = program.place("out").expect("it is there");
    let mut memory = program.memory();
    run(&program, "start", &mut memory, 0.0, &mut Vec::new());
    run(&program, "frame", &mut memory, 2.0, &mut Vec::new());
    assert_eq!(memory.get(out), 231.0);
}

/// One of two lists runs.
#[test]
fn tests_choose_the_steps() {
    let test = json!([{ "if": "five > 5", "then": ["out = 1"], "else": ["out = 2"] }]);
    let program = read(
        json!(["five"]),
        json!({ "out": 0.0 }),
        json!({ "work": test }),
    );
    let program = program.expect("it is right");
    let [five, out] = ["five", "out"].map(|name| program.place(name).expect("it is there"));
    for (input, wanted) in [(6.0, 1.0), (5.0, 2.0)] {
        let mut memory = program.memory();
        memory.set(five, input);
        run(&program, "work", &mut memory, 0.0, &mut Vec::new());
        assert_eq!(memory.get(out), wanted);
    }
}

/// Mistakes are found when a file is read, with the rule in which they are.
#[test]
fn mistakes_are_found_at_the_start() {
    let one = |step: &str| mistake(json!({ "work": [step] }));
    assert_eq!(
        one("out = six"),
        "rule \"work\": nobody knows \"six\" in \"six\""
    );
    assert!(one("five = 6").contains("nothing can change it"));
    assert!(one("two = 6").contains("nothing can change it"));
    assert!(one("out = 1 2").contains("goes on after its end"));
    assert!(one("out = min(1)").contains("a \",\" is missing"));
    assert!(one("jump").contains("is no step"));
    assert!(one("tell nothing").contains("is not in \"tells\""));
    assert!(one("go home").contains("there is no rule \"home\""));
    assert!(one("go work").contains("runs itself without waiting"));
    let later = json!({ "a": [{ "if": "1", "then": ["go b"] }], "b": ["go a"] });
    assert!(mistake(later).contains("runs itself without waiting"));
    let twice = read(json!(["out"]), json!({ "out": 0.0 }), json!({}));
    assert!(twice.is_err_and(|error| error.contains("there twice")));
    mistake(json!({ "work": [{ "if": "1", "than": [] }] }));
}

/// A delay that waits does not begin again, like a `Delay` of the engine, and only one that begins anew does, like a `RetriggerableDelay`.
#[test]
fn delays_begin_again_only_if_they_shall() {
    let rules = json!({
        "once": [{ "delay": "two", "then": "end" }],
        "anew": [{ "delay_anew": "two", "then": "end" }],
        "end": ["tell done"],
    });
    let program = read(json!([]), json!({}), rules).expect("it is right");
    let end = [program.rule("end").expect("there is such a rule")];
    let frames = |name: &str| {
        let mut memory = program.memory();
        run(&program, name, &mut memory, 0.0, &mut Vec::new());
        assert_eq!(memory.count_down(&end, 0.5), [false]);
        run(&program, name, &mut memory, 0.5, &mut Vec::new());
        (1..).find(|_| memory.count_down(&end, 0.5) == [true])
    };
    assert_eq!(["once", "anew"].map(frames), [Some(3), Some(4)]);
}

/// Rules that wait know how long they still do so: nothing while they run, -1 without a timer, and with the frames of a game their whole time in the frame that has set them. A
/// game without frames counts from the moment itself.
#[test]
fn rules_know_what_is_left() {
    let rules = json!({
        "start": [{ "timer": "two", "then": "end" }],
        "again": [{ "every": "two", "then": "end" }],
        "break": ["stop end"],
        "end": [],
        "look": [{ "left": "end", "in": "out" }],
    });
    let program = read(json!([]), json!({ "out": 0.0 }), rules).expect("it is right");
    let out = program.place("out").expect("it is there");
    let end = program.rule("end").expect("there is such a rule");
    let left = |memory: &mut Memory, now: f64| {
        run(&program, "look", memory, now, &mut Vec::new());
        memory.get(out)
    };
    let mut plain = program.memory();
    assert_eq!(left(&mut plain, 1.0), -1.0);
    run(&program, "start", &mut plain, 1.0, &mut Vec::new());
    assert_eq!((left(&mut plain, 1.5), plain.next()), (1.5, 3.0));
    let mut memory = program.memory();
    memory.keep_time(0.5);
    memory.begin_frame(1.5);
    run(&program, "again", &mut memory, 1.0, &mut Vec::new());
    assert_eq!((left(&mut memory, 1.0), memory.next()), (2.0, 3.5));
    memory.begin_frame(3.0);
    assert_eq!(left(&mut memory, 2.5), 1.0);
    memory.move_clock();
    assert_eq!(left(&mut memory, 3.0), 0.5);
    memory.end(end);
    assert_eq!((left(&mut memory, 4.0), memory.next()), (0.0, 5.5));
    assert!(!memory.finish(end));
    memory.end(end);
    run(&program, "break", &mut memory, 4.0, &mut Vec::new());
    assert!(memory.finish(end));
    assert_eq!(left(&mut memory, 4.0), -1.0);
}

/// A value goes towards another one by a step, and away from it with a step below 0, line by line as `FInterpTo_Constant` in Aimbeast (0x14129464e to 0x141294664).
#[test]
fn steps_below_zero_lead_away() {
    let rules = json!({ "move": ["value = toward(value, goal, step)"] });
    let state = json!({ "value": 0.0, "goal": 0.0, "step": 0.0 });
    let program = read(json!([]), state, rules).expect("it is right");
    let moved = |[value, goal, step]: [f64; 3]| {
        let mut memory = program.memory();
        for (name, number) in [("value", value), ("goal", goal), ("step", step)] {
            memory.set(program.place(name).expect("it is there"), number);
        }
        run(&program, "move", &mut memory, 0.0, &mut Vec::new());
        memory.get(program.place("value").expect("it is there"))
    };
    let game = |[value, goal, step]: [f64; 3]| {
        let way = goal - value;
        value + if way < -step { -step } else { step.min(way) }
    };
    for (goal, step) in [
        (10.0, 3.0),
        (-10.0, 3.0),
        (2.0, 3.0),
        (10.0, -3.0),
        (2.0, -3.0),
        (-10.0, -3.0),
    ] {
        assert_eq!(
            moved([1.0, goal, step]),
            game([1.0, goal, step]),
            "{goal} {step}"
        );
    }
    assert_eq!(moved([1.0, 10.0, -3.0]), -2.0);
    assert_eq!(moved([1.0, 2.0, -3.0]), 4.0);
    let single = |[value, goal, step]: [f32; 3]| {
        let way = goal - value;
        let way = if way < -step { -step } else { step.min(way) };
        way + value
    };
    for number in 1..5000_u32 {
        let part = |factor: u32| (number * factor % 9973) as f32 / 7.0 - 700.0;
        let value = [part(131), part(131) / 90_000.0][number as usize % 2];
        let case = [value, part(977), part(3119)];
        assert_eq!(
            moved(case.map(f64::from)),
            f64::from(single(case)),
            "{case:?}"
        );
    }
}

/// Rules that are late only run once their time has passed, and those with numbers of 32 bits round each result on the way.
#[test]
fn rules_can_count_like_a_game() {
    let read = |is_late: bool, is_single: bool| {
        let script = json!({
            "is_late": is_late,
            "is_single": is_single,
            "inputs": ["step"],
            "values": { "tenth": 0.1 },
            "state": { "sum": 0.0 },
            "tells": [],
            "rules": {
                "start": [{ "wait": "tenth", "then": "add" }],
                "add": ["sum = sum + step + tenth * 3"],
            },
        });
        from_value::<Program>(script).expect("it is right")
    };
    for (is_late, is_single, expected) in [
        (false, false, 0.1 + 0.1 * 3.0),
        (true, true, f64::from(0.1_f32 + 0.1_f32 * 3.0)),
    ] {
        let program = read(is_late, is_single);
        let mut memory = program.memory();
        memory.set(program.place("step").expect("it is there"), 0.1);
        run(&program, "start", &mut memory, 0.0, &mut Vec::new());
        let end = memory.next();
        assert_eq!(end, f64::from(0.1_f32));
        let wakes = |memory: &mut Memory, now| program.wake_first(memory, now, &mut || 0.0);
        assert_eq!(wakes(&mut memory, end), !is_late);
        assert_eq!(wakes(&mut memory, end.next_up()), is_late);
        let sum = memory.get(program.place("sum").expect("it is there"));
        assert_eq!(sum, expected);
    }
}

/// Random numbers of rules with 32 bits are rounded after each step, in the order of the game: that of 0x1410359f0 in KovaaKs, or that of `RandomFloatInRange` (0x1431a8faa) in Aimbeast.
#[test]
fn random_numbers_have_32_bits_on_the_way() {
    let orders: [fn(f32) -> f32; 2] = [
        |drawn| (0.5 - 0.2) * (drawn / 32_767.0) + 0.2,
        |drawn| drawn * (0.5 - 0.2) * (1.0 / 32_767.0) + 0.2,
    ];
    let mut found = [false, true].map(|is_scaled| {
        let script = json!({
            "is_single": true,
            "is_scaled": is_scaled,
            "inputs": ["low", "high"],
            "values": {},
            "state": { "out": 0.0 },
            "tells": [],
            "rules": { "draw": ["out = random(low, high)"] },
        });
        let program = from_value::<Program>(script).expect("it is right");
        let mut memory = program.memory();
        for (name, value) in [("low", 0.2), ("high", 0.5)] {
            memory.set(program.place(name).expect("it is there"), value);
        }
        let out = program.place("out").expect("it is there");
        let drawn = (0..=32_767_u16).map(|number| {
            let roll = f64::from(number) / 32_767.0;
            run(&program, "draw", &mut memory, 0.0, &mut vec![roll]);
            let found = memory.get(out);
            let expected = orders[usize::from(is_scaled)](f32::from(number));
            assert_eq!(found, f64::from(expected), "{number}");
            found
        });
        drawn.collect::<Vec<_>>().into_iter()
    });
    let [one, other] = &mut found;
    assert!(one.zip(other).filter(|(one, other)| one != other).count() > 1000);
}
