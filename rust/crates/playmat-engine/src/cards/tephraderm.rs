//! Tephraderm: "Whenever a creature deals damage to Tephraderm, Tephraderm deals that much damage to that creature.
//! Whenever a spell deals damage to Tephraderm, Tephraderm deals that much damage to that spell's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Tephraderm.TephradermSpellDamageTriggeredAbility",
    "new SourceDealsDamageToThisTriggeredAbility(new DamageTargetEffect(SavedDamageValue.MUCH))",
    from_spell,
)];

fn from_spell(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    let Some(seen) = game
        .watch
        .damage
        .iter()
        .rev()
        .find(|d| d.to == Target::Obj(item.card) && d.amount == item.x)
    else {
        return false;
    };
    let o = game.obj(seen.source);
    o.zone == Zone::Stack
        || (!o.def.types.is_empty()
            && o.def.types.iter().all(|t| matches!(t, CardType::Instant | CardType::Sorcery)))
}
