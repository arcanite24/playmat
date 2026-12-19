//! Tezzeret, Agent of Bolas: "-4: Target player loses X life and you gain X life, where X is twice the number of
//! artifacts you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TezzeretAgentOfBolas.TezzeretAgentOfBolasEffect2", apply)];

/// Target player loses X life and the controller gains X life, where X is twice the number of artifacts the
/// controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.has_type(p, CardType::Artifact))
        .count() as i32
        * 2;
    if count > 0 {
        if let Some(target) = cx.player(0) {
            lose_life(game, target, count);
        }
        gain_life(game, you, count);
    }
    Some(())
}
