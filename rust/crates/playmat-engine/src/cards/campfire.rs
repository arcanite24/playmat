//! Campfire: "{2}, {T}, Exile Campfire: Put all commanders you own from the command zone and from your graveyard into
//! your hand. Then shuffle your graveyard into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Campfire.CampfireEffect", apply)];

/// Moves all commander cards the controller owns from the command zone and their graveyard into their hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = game
        .command
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.owner == you && o.is_commander
        })
        .collect();
    for &c in &game.player(you).graveyard {
        if game.obj(c).is_commander {
            cards.push(c);
        }
    }
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
