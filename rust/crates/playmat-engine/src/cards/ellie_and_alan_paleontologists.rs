//! Ellie and Alan, Paleontologists: "{T}, Exile a creature card from your graveyard: Discover X, where X is the mana
//! value of the exiled card. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EllieAndAlanPaleontologists.EllieAndAlanDiscoverEffect", apply)];

/// Discovers for the mana value of the card exiled by the ability's `ExileFromGraveCost`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&card) = cx.item.cost_exiled.first() else {
        return Some(());
    };
    let mv = game.obj(card).def.mana_value() as i32;
    if !discover(game, d, cx.controller(), mv) {
        return None;
    }
    Some(())
}
