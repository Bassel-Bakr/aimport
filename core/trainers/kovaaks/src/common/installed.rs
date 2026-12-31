//! Decides whether a run may use what only a computer with the installed game knows: its models, their clothes and its bodies. A conversion may not, because it has to become the same everywhere
//! (docs/porting-followup.md, C-113).

use std::cell::Cell;
use std::future::{Future, poll_fn};
use std::pin::pin;

thread_local! {
    /// Whether the run that goes on now may not use any of that.
    static IS_CLOSED: Cell<bool> = const { Cell::new(false) };
}

/// Tells whether the run that goes on now may not use any of that.
pub(crate) fn is_closed() -> bool {
    IS_CLOSED.get()
}

/// Does something at once that may not use any of that.
pub(crate) fn without<T>(run: impl FnOnce() -> T) -> T {
    let before = IS_CLOSED.replace(true);
    let found = run();
    IS_CLOSED.set(before);
    found
}

/// Lets a run go on that may not use any of that if it is a plain one. Other runs can go on in between, so this holds for each piece of it alone.
pub(crate) async fn within<T>(is_plain: bool, run: impl Future<Output = T>) -> T {
    let mut run = pin!(run);
    poll_fn(|context| {
        let before = IS_CLOSED.replace(is_plain);
        let found = run.as_mut().poll(context);
        IS_CLOSED.set(before);
        found
    })
    .await
}
