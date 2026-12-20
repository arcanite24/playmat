//! Corpse Lunge: "As an additional cost to cast Corpse Lunge, exile a creature card from your graveyard. Corpse Lunge
//! deals damage equal to the exiled card's power to target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CorpseLunge.CorpseLungeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&exiled) = cx.item.cost_exiled.first() else {
        return Some(());
    };
    let amount = game.power_toughness(exiled).0;
    if amount > 0 {
        if let Some(target) = cx.obj(0) {
            if game.obj(target).zone == Zone::Battlefield {
                deal_damage(game, cx.source_id(), Target::Obj(target), amount, false);
            }
        }
    }
    Some(())
}
