//! Sanity Grinding: "Chroma: Reveal the top ten cards of your library. For each blue mana symbol in the mana costs of
//! the revealed cards, target opponent mills a card. Then put the cards you revealed this way on the bottom of your
//! library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SanityGrinding.SanityGrindingEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let revealed: Vec<ObjId> = game.player(you).library.iter().take(10).copied().collect();
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source.0,
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    let chroma: usize = revealed.iter().map(|&c| game.obj(c).def.cost.colored[1] as usize).sum();
    if let Some(opp) = cx.player(0) {
        let top: Vec<ObjId> = game.player(opp).library.iter().take(chroma).copied().collect();
        note(game, EventKind::Milled, Some(opp), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    if !put_on_library(game, d, you, &revealed, false, true) {
        return None;
    }
    Some(())
}
