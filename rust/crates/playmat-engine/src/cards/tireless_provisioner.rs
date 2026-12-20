//! Tireless Provisioner: "Landfall - Whenever a land you control enters, create a Food token or a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TirelessProvisioner.TirelessProvisionerEffect", apply)
    .tokens(&["FoodToken", "TreasureToken"])];

/// Asks the controller to choose Food or Treasure and creates one token of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let is_food =
        ask_choice_bool(game, d, you, "Create a Food token or a Treasure token?".into(), "Food", "Treasure")?;
    let idx = if is_food { 0 } else { 1 };
    if let Some(token) = cx.tokens.get(idx) {
        cx.create_tokens(game, d, token, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
