//! Fear, Fire, Foes!: "Damage can't be prevented this turn. Fear, Fire, Foes! deals X damage to target creature and 1
//! damage to each other creature with the same controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FearFireFoes.FearFireFoesEffect", apply)];

/// Deals X damage to the target creature, then 1 damage to each other creature controlled by the same player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let src = cx.source_id();
    let amount = cx.item.x;
    if amount > 0 {
        deal_damage(game, src, Target::Obj(target), amount, false);
    }
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_controller = game.obj(target).controller;
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if p != target && game.has_type(p, CardType::Creature) && game.obj(p).controller == target_controller {
            deal_damage(game, src, Target::Obj(p), 1, false);
        }
    }
    Some(())
}
