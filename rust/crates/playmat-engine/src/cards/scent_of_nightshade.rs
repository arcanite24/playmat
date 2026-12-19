//! Scent of Nightshade: "Reveal any number of black cards in your hand. Target creature gets -X/-X until end of
//! turn, where X is the number of cards revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScentOfNightshade.ScentOfNightshadeEffect", apply)];

/// Reveals any number of black cards from your hand and gives target creature -X/-X until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let black: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.colors(c).contains(&Color::B))
        .collect();
    let chosen = choose_cards_rounds(game, d, you, &black, 0, usize::MAX)?;
    let x = chosen.len() as i32;
    if !chosen.is_empty() {
        let zcc = cx.source.1;
        let cards = chosen.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards,
        });
    }
    if x > 0 {
        if let Some(target) = cx.obj(0) {
            if game.obj(target).zone == Zone::Battlefield {
                boost(game, target, -x, -x, Duration::EndOfTurn);
            }
        }
    }
    Some(())
}
