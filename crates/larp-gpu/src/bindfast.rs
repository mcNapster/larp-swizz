//! `LARP_BIND_FAST=1` (off unless set): a bind that changes the host list's
//! pipeline back to one the list already had skips the list's notes of it.
//!
//! At every change of pipeline the bind tells the list the pipeline's name
//! (`HostList::used_pipeline`: a lock and a search of the list's names by
//! string) and has the list keep the pipeline and its root signature
//! (`HostList::keep`: a lock and a set insert each). All three are once per
//! list: the second time they change nothing. [`Noted`] remembers, per
//! list, which pipeline, root signature and name it was told already, so a
//! list that goes back and forth between pipelines does the three once
//! each.
//!
//! Ported from larp-dilih 1.2.4.2 (GPL-3.0-or-later), via SHADDER v9.0.

use std::sync::OnceLock;

use crate::host::FastMap;

/// Whether `LARP_BIND_FAST=1` (asked once).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("LARP_BIND_FAST").is_some_and(|v| v == "1");
        if on {
            tracing::info!("draw: a list's notes of a pipeline it had already skipped (LARP_BIND_FAST=1)");
        }
        on
    })
}

/// The pipelines (with root signature and name) one host list was told of
/// since its reset.
#[derive(Default)]
pub(crate) struct Noted {
    list: u64,
    told: FastMap<(usize, usize), Box<str>>,
}

impl Noted {
    /// Whether list number `list` must be told of pipeline `pso` with root
    /// signature `root` named `name`: not if it was, under this number.
    pub(crate) fn first(&mut self, list: u64, pso: usize, root: usize, name: &str) -> bool {
        if self.list != list {
            self.told.clear();
            self.list = list;
        }
        match self.told.get(&(pso, root)) {
            Some(told) if **told == *name => false,
            _ => {
                self.told.insert((pso, root), name.into());
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn once_per_list_and_pipeline() {
        let mut n = Noted::default();
        assert!(n.first(7, 0x100, 0x200, "a"));
        assert!(!n.first(7, 0x100, 0x200, "a"));
        assert!(n.first(7, 0x101, 0x200, "a"));
        assert!(n.first(7, 0x100, 0x201, "a"));
        assert!(n.first(7, 0x100, 0x200, "b"));
        assert!(n.first(8, 0x101, 0x200, "a"));
        assert!(!n.first(8, 0x101, 0x200, "a"));
        assert!(n.first(7, 0x101, 0x200, "a"));
    }
}
