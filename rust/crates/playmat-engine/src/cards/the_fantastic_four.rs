//! The Fantastic Four: "When The Fantastic Four enter and whenever you cast a spell with power, toughness, or mana
//! value 4, choose one that hasn't been chosen this turn: create a 0/4 colorless Wall creature token with defender;
//! deal 3 damage to each opponent; put two +1/+1 counters on target creature; or draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheFantasticFour.TheFantasticFourTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new CreateTokenEffect(new WallColorlessToken()), false, null, new EntersBattlefieldTriggeredAbility(null), new SpellCastControllerTriggeredAbility(null, StaticFilters.FILTER_SPELL_A, false))",
    enters_or_four_spell,
)];

/// `ENTERS_THE_BATTLEFIELD` for this permanent, or `SPELL_CAST` by you with power, toughness, or mana value 4.
/// `OrTriggeredAbility` sets `cast_spell` only on the spell-cast branch, and `x` holds its mana value (X included).
fn enters_or_four_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return true };
    let (p, t) = game.power_toughness(spell);
    item.x == 4 || p == 4 || t == 4
}
