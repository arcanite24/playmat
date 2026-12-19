//! Shatter Assumptions: "Choose one -- Target opponent reveals their hand and discards all colorless nonland cards.
//! Target opponent reveals their hand and discards all multicolored cards."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ShatterAssumptions.ShatterAssumptionsEffect", apply).args(&["text"])];

/// Reveals target opponent's hand and makes them discard all colorless nonland cards (when arg 0 is "true") or all
/// multicolored cards (when arg 0 is "false").
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let colorless = cx.args.first().is_some_and(|s| s.trim() == "true");
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    let to_discard: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| {
            if colorless {
                !game.has_type(c, CardType::Land) && game.colors(c).is_empty()
            } else {
                game.colors(c).len() >= 2
            }
        })
        .collect();
    for c in to_discard {
        if game.obj(c).zone == Zone::Hand {
            discard_card(game, opp, c);
        }
    }
    Some(())
}
