//! The format of `.sce` files (docs/kovaaks-sce-format.md): their lines, settings and sections, and the
//! values and objects of a JSON map. This layer knows no feature.

pub mod format;
pub(crate) mod header;
pub(crate) mod json;
pub(crate) mod kinds;
pub(crate) mod lengths;
pub(crate) mod names;
pub(crate) mod objects;
pub(crate) mod paces;
pub(crate) mod profiles;
pub(crate) mod recordings;
pub(crate) mod sections;
pub(crate) mod templates;
pub(crate) mod text;
pub(crate) mod value;
