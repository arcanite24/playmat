//! Pyretic Rebirth: "Return target artifact or creature card from your graveyard to your hand. Pyretic Rebirth deals
//! damage equal to that card's mana value to up to one target creature or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PyreticRebirth.PyreticRebirthTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Hand);
    if let Some(target) = cx.obj(1) {
        if game.obj(target).zone == Zone::Battlefield {
            deal_damage(game, cx.source_id(), Target::Obj(target), mv, false);
        }
    }
    Some(())
}
