//! Larp Swizz: our own game menu, built into the layer. Its pages follow
//! the settings pages in the F10 menu (`crate::settings::menu`), drawn by
//! our overlay; what they do runs inside the game through its script
//! natives, called from the layer ([`natives`]).

mod features;
mod game;
pub mod natives;
pub mod pages;

/// Binds the natives and puts the tick in place: from `apps/larp`, before
/// the title runs. `LARP_SWIZZ_MENU=0` leaves the game alone (the pages
/// still show, and say nothing runs).
pub fn install(base: usize) {
    if matches!(std::env::var("LARP_SWIZZ_MENU").as_deref(), Ok("0") | Ok("off")) {
        println!("swizz          menu features off (LARP_SWIZZ_MENU=0)");
        return;
    }
    natives::install(base);
}
