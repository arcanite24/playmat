//! Putrid Cyclops: "When Putrid Cyclops enters the battlefield, scry 1, then reveal the top card of your library.
//! Putrid Cyclops gets -X/-X until end of turn, where X is that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PutridCyclops.PutridCyclopEffect", apply)];

/// Scries 1, reveals the top card of the controller's library, and gives this creature -X/-X until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let rule = item_rule(game, cx.item);
    if !scry(game, d, you, 1, &rule) {
        return None;
    }
    if let Some(card) = game.player(you).library.first().copied() {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        let mv = game.obj(card).def.mana_value() as i32;
        boost(game, src, -mv, -mv, Duration::EndOfTurn);
    }
    Some(())
}
