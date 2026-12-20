//! The Lost and the Damned: "Whenever a land you control enters from anywhere other than your hand or you cast a
//! spell from anywhere other than your hand, create a 3/3 red Spawn creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheLostAndTheDamned.TheLostAndTheDamnedTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new CreateTokenEffect(new SpawnToken()), new EntersBattlefieldAllTriggeredAbility(null, StaticFilters.FILTER_CONTROLLED_PERMANENT_LAND), new SpellCastControllerTriggeredAbility(null, StaticFilters.FILTER_SPELL_A, false))",
    not_from_your_hand,
)];

/// Matches `TheLostAndTheDamnedTriggeredAbility.checkTrigger`: a land you control entered from a zone other than your
/// hand (or you don't own it), or you cast a spell from a zone other than your hand (or you don't own it). Checked as
/// it triggers only.
fn not_from_your_hand(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let you = item.controller;
    if let Some(spell) = item.cast_spell {
        let o = game.obj(spell);
        return o.cast_from != Some(Zone::Hand) || o.owner != you;
    }
    if let Some(land) = item.entering {
        let o = game.obj(land);
        return o.entered_from != Some(Zone::Hand) || o.owner != you;
    }
    false
}
