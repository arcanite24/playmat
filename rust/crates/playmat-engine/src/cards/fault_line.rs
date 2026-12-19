//! Fault Line: "Fault Line deals X damage to each creature without flying and each player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaultLine.FaultLineEffect", apply)];

/// Deals X damage to each creature without flying on the battlefield, then to each living player in turn order.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.has_type(p, CardType::Creature) && !game.has_ability(p, &AbilityDef::FlyingAbility) {
            deal_damage(game, src, Target::Obj(p), amount, false);
        }
    }
    let n = game.seats();
    for offset in 0..n {
        let seat = (controller + offset) % n;
        if !game.player(seat).lost {
            deal_damage(game, src, Target::Player(seat), amount, false);
        }
    }
    Some(())
}
