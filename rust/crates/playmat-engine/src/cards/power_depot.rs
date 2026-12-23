//! Power Depot: "{T}: Add one mana of any color. Spend this mana only to cast artifact spells or activate abilities
//! of artifacts."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("PowerDepot.PowerDepotManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_type(cx.on, CardType::Artifact)
}
