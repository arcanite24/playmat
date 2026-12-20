//! Nine-Fingers Keene: "Whenever Nine-Fingers Keene deals combat damage to a player, look at the top nine cards of
//! your library. You may put a Gate card from among them onto the battlefield. Then if you control nine or more Gates,
//! put the rest into your hand. Otherwise, put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NineFingersKeene.NineFingersKeeneEffect", apply)];

/// Looks at the top nine cards of your library, lets you put a Gate card among them onto the battlefield, and then
/// puts the rest into your hand if you control nine or more Gates, otherwise on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(9).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let gates: Vec<ObjId> = cards.iter().copied().filter(|&c| game.has_subtype(c, "Gate")).collect();
    let chosen = choose_cards(game, d, you, &cards, &gates, 0, 1, "")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    let controlled_gates = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && !game.obj(o).phased_out && game.has_subtype(o, "Gate"))
        .count();
    if controlled_gates >= 9 {
        for c in rest {
            game.move_to(c, Zone::Hand);
        }
    } else if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
