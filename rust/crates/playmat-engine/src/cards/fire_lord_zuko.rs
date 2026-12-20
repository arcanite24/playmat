//! Fire Lord Zuko: "Firebending X, where X is Fire Lord Zuko's power. Whenever you cast a spell from exile and
//! whenever a permanent you control enters from exile, put a +1/+1 counter on each creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FireLordZuko.FireLordZukoTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new AddCountersAllEffect(CounterType.P1P1.createInstance(), StaticFilters.FILTER_CONTROLLED_CREATURE), new SpellCastControllerTriggeredAbility(Zone.BATTLEFIELD, null, StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.NONE, Zone.EXILED), new EntersBattlefieldAllTriggeredAbility(null, StaticFilters.FILTER_CONTROLLED_PERMANENT))",
    from_exile,
)];

/// `SPELL_CAST` (already filtered to exile in the base trigger) or `ENTERS_THE_BATTLEFIELD` from exile.
fn from_exile(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if item.cast_spell.is_some() {
        return true;
    }
    item.entering.is_some_and(|id| game.obj(id).entered_from == Some(Zone::Exile))
}
