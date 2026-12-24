//! Skyfire Kirin: "Flying. Whenever you cast a Spirit or Arcane spell, you may gain control of target creature with
//! that spell's mana value until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::target("SkyfireKirin.SkyfireKirinAdjuster", "new TargetCreaturePermanent()", same_mv_as_spell),
    Handler::effect("SkyfireKirin.SkyfireKirinEffect", apply),
];

/// Matches creatures whose mana value equals the triggering Spirit or Arcane spell's mana value.
fn same_mv_as_spell(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let item = if game.targeting_trigger {
        game.stack.last()
    } else {
        game.resolving_item.as_ref()
    };
    let Some(spell) = item.and_then(|i| i.cast_spell) else {
        return false;
    };
    let mv = game.obj(spell).def.mana_value();
    game.obj(id).def.mana_value() == mv
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let eff = EffectDef::GainControlTargetEffect { duration: "EndOfTurn".into() };
    cx.run_on(game, d, &[eff], vec![Target::Obj(target)]);
    Some(())
}
