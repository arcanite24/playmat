//! Soldevi Machinist: "{T}: Add {C}{C}. Spend this mana only to activate abilities of artifacts."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("SoldeviMachinist.SoldeviMachinistManaBuilder", spend_artifact_ability)];

fn spend_artifact_ability(game: &Game, cx: &SpendCx) -> bool {
    cx.ability && game.has_type(cx.on, CardType::Artifact)
}
