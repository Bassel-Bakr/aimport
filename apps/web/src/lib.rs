//! The app in a browser, as WebAssembly (docs/web.md).
//!
//! The page asks for room, writes a question there, lets it be answered, and reads the answer. Both are a line of
//! text and maybe the content of a file after it.

mod app;
mod game;
mod run;
mod shelf;
mod zip;

use std::cell::RefCell;

use app::App;

/// Everything that stays between two questions.
#[derive(Default)]
struct Desk {
    /// The app.
    app: App,
    /// The question.
    question: Vec<u8>,
    /// The answer to the last one.
    answer: Vec<u8>,
}

thread_local! {
    /// The only desk, because a browser has only one thread for this.
    static DESK: RefCell<Desk> = RefCell::default();
}

/// Makes room for a question with some number of bytes, and returns where that is.
#[unsafe(no_mangle)]
pub extern "C" fn room(size: usize) -> *mut u8 {
    DESK.with_borrow_mut(|desk| {
        desk.question = vec![0; size];
        desk.question.as_mut_ptr()
    })
}

/// Reads the numbers of the program out of the question (docs/constants.md). It has to be the first one.
#[unsafe(no_mangle)]
pub extern "C" fn load() {
    let content = DESK.with_borrow_mut(|desk| std::mem::take(&mut desk.question));
    let content = String::from_utf8(content).expect("the numbers are text");
    convert::load(content.leak());
    desk::DESK.load();
    archive::ARCHIVE.load();
}

/// Answers the question, and returns the number of bytes of the answer.
#[unsafe(no_mangle)]
pub extern "C" fn ask() -> usize {
    DESK.with_borrow_mut(|desk| {
        let question = std::mem::take(&mut desk.question);
        desk.answer = desk.app.answer(&question);
        desk.answer.len()
    })
}

/// Returns where the answer is.
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    DESK.with_borrow(|desk| desk.answer.as_ptr())
}
