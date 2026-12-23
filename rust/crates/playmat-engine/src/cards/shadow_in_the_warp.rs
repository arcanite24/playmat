//! Shadow in the Warp: "The first creature spell you cast each turn costs {2} less to cast. Whenever an opponent
//! casts their first noncreature spell each turn, Shadow in the Warp deals 2 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("ShadowInTheWarp.FirstCastCreatureSpellPredicate", first_creature_spell),
    Handler::trigger(
        "ShadowInTheWarp.ShadowInTheWarpTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new DamageTargetEffect(2), StaticFilters.FILTER_SPELL_A_NON_CREATURE, false, SetTargetPointer.PLAYER)",
        opponent_first_noncreature,
    ),
];

fn first_creature_spell(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if !game.has_type(id, CardType::Creature) {
        return false;
    }
    if game.obj(id).zone == Zone::Stack {
        game.watch.spells.iter().find(|s| s.caster == you && s.creature).is_none_or(|s| s.card == id)
    } else {
        !game.watch.spells.iter().any(|s| s.caster == you && s.creature)
    }
}

fn opponent_first_noncreature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Player(caster)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    if caster == item.controller {
        return false;
    }
    game.watch.spells.iter().filter(|s| s.caster == caster && !s.creature).count() == 1
}
