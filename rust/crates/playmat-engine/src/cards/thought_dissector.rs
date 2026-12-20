//! Thought Dissector: "{X}, {T}: Target opponent reveals cards from the top of their library until an artifact
//! card or X cards are revealed, whichever comes first. If an artifact card is revealed this way, put it onto the
//! battlefield under your control and sacrifice Thought Dissector. Put the rest of the revealed cards into that
//! player's graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThoughtDissector.ThoughtDissectorEffect", apply)];

/// Target opponent reveals from the top of their library matching XMage's loop (increments count before checking
/// `count > max`). If an artifact card is revealed, puts it onto the battlefield under the controller's control and
/// sacrifices the source; then puts the non-artifact cards collected into that opponent's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let max = cx.item.x;
    if max <= 0 {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let lib = game.player(opp).library.clone();
    let mut count = 0;
    let mut artifact: Option<ObjId> = None;
    let mut non_artifacts: Vec<ObjId> = Vec::new();
    let mut reveal: Vec<ObjId> = Vec::new();
    for card in lib {
        reveal.push(card);
        if game.has_type(card, CardType::Artifact) {
            artifact = Some(card);
            break;
        }
        count += 1;
        if count > max {
            break;
        }
        non_artifacts.push(card);
    }
    if !reveal.is_empty() {
        let shown = reveal.iter().copied().map(|c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    if let Some(card) = artifact {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
        if cx.source_on_battlefield(game) {
            sacrifice(game, src);
        }
    }
    for c in non_artifacts {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
