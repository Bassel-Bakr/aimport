//! The events of a bot. Each one has something that starts it, such as a timer or a hit, and does
//! something then, such as a jump. Most features have events of their own.

pub(crate) mod acts;
pub(crate) mod read;
#[cfg(test)]
mod tests;
pub(crate) mod write;
