//! Ambulatory Reactor: "Artifact creatures you control have '{T}: Add {C}. Spend this mana only to cast an artifact
//! spell or activate an ability of an artifact source.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("AmbulatoryReactor.AmbulatoryReactorManaBuilder", spend)];

/// True when spending the mana on an artifact spell or an ability of an artifact source.
fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_type(cx.on, CardType::Artifact)
}
