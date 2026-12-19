//! Tunnel Vision: "Choose a card name. Target player reveals cards from the top of their library until a card with
//! that name is revealed. If it is, that player puts the rest of the revealed cards into their graveyard and puts the
//! card with the chosen name on top of their library. Otherwise, the player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TunnelVision.TunnelVisionEffect", apply)];

/// Reveals cards from the top of target player's library until a card matching the chosen name is revealed; moves the
/// rest to the graveyard and puts the named card on top, or shuffles if none matched.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let Some(name) = game.obj(cx.source_id()).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let lib = game.player(target_player).library.clone();
    let mut to_reveal: Vec<ObjId> = Vec::new();
    let mut named_card: Option<ObjId> = None;
    for c in lib {
        to_reveal.push(c);
        if game.obj(c).name() == name {
            named_card = Some(c);
            break;
        }
    }
    if !to_reveal.is_empty() {
        let cards = to_reveal.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    if let Some(named) = named_card {
        for c in to_reveal {
            if c != named {
                game.move_to(c, Zone::Graveyard);
            }
        }
        if !put_on_library(game, d, target_player, &[named], true, true) {
            return None;
        }
    } else {
        let mut library = std::mem::take(&mut game.player_mut(target_player).library);
        game.rng.shuffle(&mut library);
        game.player_mut(target_player).library = library;
    }
    Some(())
}
