//! Gallifrey Council Chamber: "{T}: Add one mana of any color. Spend this mana only to cast a Time Lord or Alien
//! spell or activate an ability of a Time Lord or Alien."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("GallifreyCouncilChamber.GallifreyCouncilChamberManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_subtype(cx.on, "Time Lord") || game.has_subtype(cx.on, "Alien")
}
