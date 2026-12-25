//! Rumbling Aftershocks: "Whenever you cast a kicked spell, you may have Rumbling Aftershocks deal damage to any
//! target equal to the number of times that spell was kicked."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RumblingAftershocks.RumblingAftershocksTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new RumblingAftershocksDealDamageEffect(), StaticFilters.FILTER_SPELL_A, true)",
        is_kicked_spell,
    ),
    Handler::effect("RumblingAftershocks.RumblingAftershocksDealDamageEffect", deal_kicked_damage),
];

fn is_kicked_spell(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_some_and(|sp| game.kicked_count_of(sp) > 0)
}

fn deal_kicked_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.cast_spell.map_or(0, |sp| game.kicked_count_of(sp) as i32);
    if damage <= 0 {
        return Some(());
    }
    let Some(target) = cx.legal.first().and_then(|g| g.first()).copied() else {
        return Some(());
    };
    deal_damage(game, cx.source_id(), target, damage, false);
    Some(())
}
