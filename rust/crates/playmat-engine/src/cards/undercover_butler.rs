//! Undercover Butler: "Whenever Undercover Butler attacks the player with the most life or tied for most life, it can't
//! be blocked this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "UndercoverButler.UndercoverButlerAbility",
    "new AttacksOpponentWithMostLifeTriggeredAbility(new CantBeBlockedSourceEffect(Duration.EndOfTurn), false)",
    attacks_player_with_most_life,
)];

/// Tightens `AttacksOpponentWithMostLife` to match `PlayerWithTheMostLifePredicate` (comparing against all non-lost
/// players, including the controller). Returns true on resolution since Java has no intervening-if check.
fn attacks_player_with_most_life(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let o = game.obj(t.card);
    if o.attacking_pw.is_some() {
        return false;
    }
    let Some(defender) = o.attacking else {
        return false;
    };
    let max_life = (0..game.seats())
        .filter(|&p| !game.player(p).lost)
        .map(|p| game.player(p).life)
        .max()
        .unwrap_or(i32::MIN);
    !game.player(defender).lost && game.player(defender).life >= max_life
}
