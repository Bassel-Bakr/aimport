//! Which aim profiles have become simple (0x141031fb0 and 0x1411672d0 in KovaaKs, docs/porting-followup.md, C-108).
//!
//! All bots of a scenario share its profiles. One that neither fights nor moves makes each profile that it loads simple, for itself and for
//! whoever loads it later. Who has loaded it before keeps what he has.

#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_macros))]

use super::aim::Sight;
use super::being::Being;
use std::sync::Arc;

/// What an aim profile of a scenario is for the bots that load it.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    /// Its number.
    pub profile: usize,
    /// Whether the bot that loads it makes it simple.
    pub is_changed: bool,
    /// The same profile after that.
    pub simple: Arc<Sight>,
}

impl Being<'_> {
    /// Loads its aim profiles, of which these are simple by now. It takes one of them later (0x141032c70).
    pub(super) fn load_sights(&mut self, simple: &mut [bool]) {
        for shared in self
            .member
            .arsenal
            .sights
            .iter()
            .filter_map(|sight| sight.shared.as_ref())
        {
            simple[shared.profile] |= shared.is_changed;
        }
        self.simple.copy_from_slice(simple);
    }

    /// Returns a profile as it has loaded it.
    pub(super) fn sight(&self, sight: &Arc<Sight>) -> Arc<Sight> {
        let shared = sight
            .shared
            .as_ref()
            .filter(|shared| self.simple[shared.profile]);
        shared.map_or(sight, |shared| &shared.simple).clone()
    }
}
