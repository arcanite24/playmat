//! Vengeful Rebirth: "Return target card from your graveyard to your hand. If you return a nonland card to your hand
//! this way, Vengeful Rebirth deals damage equal to that card's mana value to any target. Exile Vengeful Rebirth."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VengefulRebirth.VengefulRebirthEffect", apply)];

/// Returns the targeted card from the graveyard to hand; if it is nonland, deals damage equal to its mana value
/// to the second target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Hand);
    if game.obj(card).zone != Zone::Hand || game.has_type(card, CardType::Land) {
        return Some(());
    }
    let damage = game.obj(card).def.mana_value() as i32;
    if damage > 0 {
        if let Some(target) = cx.target(1) {
            deal_damage(game, cx.source_id(), target, damage, false);
        }
    }
    Some(())
}
