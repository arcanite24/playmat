//! Renewed Solidarity: "As this enchantment enters, choose a creature type. Creatures you control of the chosen type
//! get +1/+0. At the beginning of your end step, for each token you control of the chosen type that entered this
//! turn, create a token that's a copy of it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RenewedSolidarity.RenewedSolidarityEffect", apply)];

/// Creates a token copy of each token you control of the chosen creature type that entered the battlefield this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(subtype) = game.obj(cx.source_id()).chosen_type.clone() else {
        return Some(());
    };
    let turn = game.turn;
    let tokens: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you
                && !o.phased_out
                && o.token
                && o.entered_turn == turn
                && game.has_subtype(p, &subtype)
        })
        .collect();
    for tok in tokens {
        if game.obj(tok).zone == Zone::Battlefield {
            token_copy(game, d, tok, you, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
