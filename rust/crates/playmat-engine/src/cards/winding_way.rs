//! Winding Way: "Choose creature or land. Reveal the top four cards of your library. Put all cards of the chosen
//! type revealed this way into your hand and the rest into your graveyard."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("WindingWay.WindingWayEffect", apply)];

/// Asks the controller to choose Creature or Land, reveals the top four cards of their library, puts cards matching
/// the chosen type into their hand, and puts the rest into their graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let is_creature = ask_choice_bool(game, d, you, "Creature or Land?".into(), "Creature", "Land")?;
    let wanted = if is_creature { CardType::Creature } else { CardType::Land };
    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    if !top.is_empty() {
        game.revealed.push(Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: top.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    let mut to_hand = Vec::new();
    let mut to_gy = Vec::new();
    for c in top {
        if game.has_type(c, wanted) {
            to_hand.push(c);
        } else {
            to_gy.push(c);
        }
    }
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    for c in to_gy {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
