//! Tainted Pact: "Exile the top card of your library. You may put that card into your hand unless it has the same
//! name as another card exiled this way. Repeat this process until you put a card into your hand or you exile two
//! cards with the same name, whichever comes first."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("TaintedPact.TaintedPactEffect", apply)];

/// Exiles cards from the top of the controller's library one at a time until either a duplicate name is exiled or
/// the controller chooses to put an exiled card into their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut names: HashSet<String> = HashSet::new();
    while !game.player(you).library.is_empty() {
        let card = game.player(you).library[0];
        game.move_to(card, Zone::Exile);
        let name = game.obj(card).name().to_string();
        if !names.insert(name.clone()) {
            break;
        }
        let message = format!("Put {name} into your hand?");
        if choose_use(game, d, you, &message)? {
            game.move_to(card, Zone::Hand);
            break;
        }
    }
    Some(())
}
