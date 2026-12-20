//! Scrounge: "Target opponent chooses an artifact card in their graveyard. Put that card onto the battlefield under
//! your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Scrounge.ScroungeEffect", apply)];

/// Target opponent chooses an artifact card in their graveyard (non-targeting), then it enters the battlefield under
/// your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let candidates: Vec<ObjId> = game
        .player(opp)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, opp, &candidates, &candidates, 1, 1, "artifact card in your graveyard")?;
    if let Some(&card) = picked.first() {
        if game.obj(card).zone == Zone::Graveyard {
            let line = format!("Scrounge: {} has chosen {}", log::player(opp), log::object(game, card));
            log::inform(game, line);
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
