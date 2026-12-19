//! Decree of Annihilation: "Exile all artifacts, creatures, and lands from the battlefield, all cards from all
//! graveyards, and all cards from all hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DecreeOfAnnihilation.DecreeOfAnnihilationEffect", apply)];

/// Exiles all active artifacts, creatures, and lands on the battlefield plus every card in each living player's hand
/// and graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out
                && (game.has_type(o, CardType::Artifact)
                    || game.has_type(o, CardType::Creature)
                    || game.has_type(o, CardType::Land))
        })
        .collect();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        cards.extend(game.player(p).hand.iter().copied());
        cards.extend(game.player(p).graveyard.iter().copied());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
