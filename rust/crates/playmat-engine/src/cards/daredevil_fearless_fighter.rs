//! Daredevil, Fearless Fighter: "Whenever a source you control deals damage to you, Daredevil deals that much damage
//! to target opponent. Whenever Daredevil attacks, exile the top card of your library. Daredevil deals damage to you
//! equal to that card's mana value. You may play it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DaredevilFearlessFighter.DaredevilFearlessFighterTriggeredAbility",
        "new DamagedPlayerTriggeredAbility(new DamageTargetEffect(SavedDamageValue.MUCH))",
        your_source_deals_damage_to_you,
    ),
    Handler::effect("DaredevilFearlessFighter.DaredevilFearlessFighterEffect", apply),
];

fn your_source_deals_damage_to_you(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    // `waiting()` checks `checking_item` after fire-time check already passed; `resolve_stack_item` re-checks
    // `resolving_item` once targets are already chosen. A fresh trigger fired during our own resolution has empty
    // `item.targets`, so do not bypass via `resolving_item` when Daredevil deals damage to an opponent.
    if game.checking_item.as_ref().is_some_and(same)
        || (!item.targets.is_empty() && game.resolving_item.as_ref().is_some_and(same))
    {
        return true;
    }
    let you = item.controller;
    let damaged_you = item.targets.first().and_then(|g| g.first()).copied() == Some(Target::Player(you))
        || game.player_damage_batch.last().is_some_and(|&(src, p, _, _)| p == you && Some(src) == item.entering);
    damaged_you && item.entering.is_some_and(|src| game.obj(src).controller == you)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let mv = game.obj(card).def.mana_value() as i32;
    let turn = game.turn;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.exiled_for_source.push((cx.source.0, cx.source.1, card));
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.any_mana = false;
        o.cast_only = false;
        o.exiled_face_down = false;
    }
    deal_damage(game, cx.source_id(), Target::Player(you), mv, false);
    Some(())
}
