//! Cyclops Gladiator: "Whenever Cyclops Gladiator attacks, you may have it deal damage equal to its power to target
//! creature defending player controls. If you do, that creature deals damage equal to its power to Cyclops Gladiator."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CyclopsGladiator.CyclopsGladiatorEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cyclops = cx.source_id();
    let cp = game.power_toughness(cyclops).0;
    deal_damage(game, cyclops, Target::Obj(target), cp, false);
    let tp = game.power_toughness(target).0;
    deal_damage(game, target, Target::Obj(cyclops), tp, false);
    Some(())
}
