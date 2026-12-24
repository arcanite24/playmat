//! Osgood, Operation Double: "{T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of
//! an artifact."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("OsgoodOperationDoubleManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_type(cx.on, CardType::Artifact)
}
