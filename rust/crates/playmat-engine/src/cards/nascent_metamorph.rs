//! Nascent Metamorph: "Whenever Nascent Metamorph attacks or blocks, target opponent reveals cards from the top of
//! their library until they reveal a creature card. Nascent Metamorph becomes a copy of that card until end of
//! turn. Then that player puts all cards revealed this way on the bottom of their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NascentMetamorph.NascentMetamorphEffect", apply)];

/// Reveals from the top of the targeted opponent's library until a creature card is revealed, makes this permanent
/// become a copy of it until end of turn, then puts all revealed cards on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let mut to_reveal = Vec::new();
    let mut to_copy = None;
    for &c in &game.player(opp).library {
        to_reveal.push(c);
        if game.has_type(c, CardType::Creature) {
            to_copy = Some(c);
            break;
        }
    }
    if let Some(card) = to_copy {
        if cx.source_on_battlefield(game) {
            let copy = game.obj(card).copiable();
            become_copy_until_end_of_turn(game, cx.source_id(), copy);
        }
    }
    if !to_reveal.is_empty() && !put_on_library(game, d, opp, &to_reveal, false, false) {
        return None;
    }
    Some(())
}
