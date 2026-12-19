//! Knowledge Pool: "Imprint - When Knowledge Pool enters, each player exiles the top three cards of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KnowledgePool.KnowledgePoolExileThreeCardsEffect", apply)];

/// Each living player in turn order exiles the top three cards of their library into Knowledge Pool's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source;
    let seats = game.seats();
    for offset in 0..seats {
        let seat = (controller + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(seat).library.iter().take(3).copied().collect();
        for card in top {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                game.obj_mut(card).exiled_with = Some(src);
                game.exiled_for_source.push((src.0, src.1, card));
            }
        }
    }
    Some(())
}
