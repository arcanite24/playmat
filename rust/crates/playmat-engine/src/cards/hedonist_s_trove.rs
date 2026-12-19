//! Hedonist's Trove: "When Hedonist's Trove enters the battlefield, exile all cards from target opponent's
//! graveyard." (Its static play/cast effects are separate classes.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HedonistsTrove.HedonistsTroveExileEffect", apply)];

/// Exiles every card from target opponent's graveyard into this permanent's exile zone (`exiled_for_source`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let cards = game.player(opp).graveyard.clone();
    if cards.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}
