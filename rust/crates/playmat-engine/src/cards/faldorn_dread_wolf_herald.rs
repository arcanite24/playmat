//! Faldorn, Dread Wolf Herald: "Whenever you cast a spell from exile or a land you control enters from exile, create
//! a 2/2 green Wolf creature token. {1}, {T}, Discard a card: Exile the top card of your library. You may play it
//! this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FaldornDreadWolfHerald.FaldornDreadWolfHeraldTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new CreateTokenEffect(new WolfToken()), new EntersBattlefieldControlledTriggeredAbility(null, StaticFilters.FILTER_LAND), new SpellCastControllerTriggeredAbility(null, StaticFilters.FILTER_SPELL_A, false))",
    from_exile,
)];

/// `ENTERS_THE_BATTLEFIELD` of a land you control from exile, or `SPELL_CAST` of a spell you cast from exile.
/// Checked as it triggers only.
fn from_exile(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if let Some(id) = item.entering {
        return game.obj(id).entered_from == Some(Zone::Exile);
    }
    if let Some(spell) = item.cast_spell {
        return game.obj(spell).cast_from == Some(Zone::Exile);
    }
    false
}
