//! Sewer Nemesis: "As Sewer Nemesis enters, choose a player. Sewer Nemesis's power and toughness are each equal to
//! the number of cards in the chosen player's graveyard. Whenever the chosen player casts a spell, that player mills
//! a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("SewerNemesis.CardsInTargetOpponentsGraveyardCount", chosen_gy_size),
    Handler::trigger(
        "SewerNemesis.SewerNemesisTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new MillCardsTargetEffect(1), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
        is_chosen_player,
    ),
];

/// Number of cards in the graveyard of the player chosen as Sewer Nemesis entered (0 if none chosen).
fn chosen_gy_size(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.obj(source).chosen_player.map_or(0, |p| game.player(p).graveyard.len() as i32)
}

/// `SPELL_CAST` by the player chosen as Sewer Nemesis entered; skips recheck on resolution since it is not an
/// intervening "if".
fn is_chosen_player(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(chosen) = game.obj(item.card).chosen_player else { return false };
    matches!(item.targets.first().and_then(|ts| ts.first()), Some(Target::Player(p)) if *p == chosen)
}
