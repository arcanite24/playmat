//! Vigean Intuition: "Choose a card type, then reveal the top four cards of your library. Put all cards of the chosen
//! type revealed this way into your hand and the rest into your graveyard."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("VigeanIntuition.VigeanIntuitionEffect", apply)];

const TYPES: [(&str, CardType); 8] = [
    ("Artifact", CardType::Artifact),
    ("Creature", CardType::Creature),
    ("Enchantment", CardType::Enchantment),
    ("Instant", CardType::Instant),
    ("Land", CardType::Land),
    ("Planeswalker", CardType::Planeswalker),
    ("Sorcery", CardType::Sorcery),
    ("Kindred", CardType::Kindred),
];

/// Prompts the controller to choose a card type, reveals the top four cards of their library, puts cards of the
/// chosen type into their hand, and puts the rest into their graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = TYPES.iter().map(|(name, _)| (*name).to_string()).collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices };
    let chosen_type = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some((_, ct)) = TYPES.iter().find(|(name, _)| *name == t) {
                    break *ct;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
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
        if game.has_type(c, chosen_type) {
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
