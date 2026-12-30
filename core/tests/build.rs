//! Tells the tests on which code a played run depends (`memory/code.rs`).

/// How the code is found.
#[path = "memory/code.rs"]
mod code;

use std::path::Path;

/// Looks at the code again each time that it has changed.
fn main() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for (_, folder) in code::CRATES.into_iter().chain([code::CONVERTER]) {
        println!("cargo::rerun-if-changed={}", core.join(folder).display());
    }
    println!(
        "cargo::rerun-if-changed={}",
        core.join("../Cargo.lock").display()
    );
    println!("cargo::rerun-if-changed=memory/code.rs");
    let versions = std::fs::read_to_string(core.join("../Cargo.lock"));
    let versions = versions.expect("the workspace has one");
    let compiler = std::process::Command::new(std::env::var_os("RUSTC").expect("cargo sets it"));
    let compiler = { compiler }.arg("-vV").output().expect("the compiler runs");
    let tell = |name: &str, mark: [u64; 2]| {
        let [one, other] = code::mark(&(mark, &versions, &compiler.stdout));
        println!("cargo::rustc-env={name}={one:016x}{other:016x}");
    };
    tell("CODE_OF_CONVERTER", code::converter(&core).1);
    for (trainer, [(_, whole), (_, part)]) in code::all(&core) {
        let name = trainer.to_uppercase();
        tell(&format!("WHOLE_CODE_OF_{name}"), whole);
        tell(&format!("CODE_OF_{name}"), part);
    }
}
