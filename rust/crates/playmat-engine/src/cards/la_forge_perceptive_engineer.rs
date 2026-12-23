//! La Forge, Perceptive Engineer: "{T}: Add {U}. Spend this mana only to cast an artifact spell."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("LaForgePerceptiveEngineer.LaForgeSpellManaBuilder", spend_artifact)];

fn spend_artifact(game: &Game, cx: &SpendCx) -> bool {
    cx.spell() && game.has_type(cx.on, CardType::Artifact)
}
