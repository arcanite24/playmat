//! Chain Assassination: "Freerunning {1}{B}. Destroy target creature. If another creature died this turn, draw a
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainAssassination.ChainAssassinationEffect", apply)];

/// Checks Morbid before destroying the targeted creature; if a creature had already died this turn, draws a card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let morbid = game.creature_died;
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    destroy(game, target);
    if morbid {
        let you = cx.controller();
        if !game.player(you).lost {
            draw(game, you, 1);
        }
    }
    Some(())
}
