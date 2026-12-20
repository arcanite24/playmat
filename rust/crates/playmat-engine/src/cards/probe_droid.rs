//! Probe Droid: "When Probe Droid enters, target player reveals their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ProbeDroid.ProbeDroidEffect", apply)];

/// Reveals all cards currently in the targeted player's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let player = cx.player(0)?;
    let cards: Vec<(ObjId, Zone)> = game.player(player).hand.iter().map(|c| (*c, Zone::Hand)).collect();
    if !cards.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    Some(())
}
