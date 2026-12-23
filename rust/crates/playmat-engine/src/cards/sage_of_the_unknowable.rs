//! Sage of the Unknowable: "{T}: Add {C}. Spend this mana only to cast a colorless spell or to activate an
//! ability."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("SageOfTheUnknowable.SageOfTheUnknowableManaBuilder", spend_colorless_or_ability)];

fn spend_colorless_or_ability(game: &Game, cx: &SpendCx) -> bool {
    cx.ability || (cx.spell() && game.colors(cx.on).is_empty())
}
