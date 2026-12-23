//! Sorin of House Markov // Sorin, Ravenous Neonate: "-6: Gain control of target creature. It becomes a Vampire in
//! addition to its other types. Put a lifelink counter on it if you control a white permanent other than that
//! creature or Sorin."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("SorinOfHouseMarkov.SorinRavenousNeonatePredicate", pred)];

fn pred(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let first_target = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.targets.iter().flatten().next().copied());
    !matches!(first_target, Some(Target::Obj(t)) if t == id)
}
