//! The Frightful Four: "Menace. Whenever an opponent casts their first noncreature spell each turn, that player
//! loses life equal to that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TheFrightfulFour.TheFrightfulFourTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new TheFrightfulFourEffect(), StaticFilters.FILTER_SPELL_NON_CREATURE, false, SetTargetPointer.PLAYER)",
        is_first_opp_noncreature,
    ),
    Handler::effect("TheFrightfulFour.TheFrightfulFourEffect", apply),
];

fn is_first_opp_noncreature(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(Target::Player(caster)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    if caster == item.controller {
        return false;
    }
    let Some(spell) = item.cast_spell else {
        return false;
    };
    game.watch
        .spells
        .iter()
        .filter(|s| s.caster == caster && !s.creature)
        .map(|s| s.card)
        .next()
        == Some(spell)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let mv = game
        .watch
        .spells
        .iter()
        .rev()
        .find(|s| s.card == spell)
        .map(|s| s.mv)
        .unwrap_or_else(|| game.obj(spell).def.mana_value() as i32);
    if mv > 0 {
        lose_life_by(game, opp, mv, Some(cx.source_id()), false);
    }
    Some(())
}
