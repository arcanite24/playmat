//! Citanul Flute: "{X}, {T}: Search your library for a creature card with mana value X or less, reveal it, put it into
//! your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CitanulFlute.CitanulFluteSearchEffect", apply)];

/// Searches the controller's library for a creature card with mana value X or less, reveals it, puts it into hand,
/// then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let filter = Filter(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Mv { cmp: Cmp::FewerThan, n: cx.item.x + 1 },
    ]);
    let chosen = search_library(game, d, controller, &filter, 1, 1, src)?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Library {
            if log::kept(game) {
                log::inform(game, format!("{} reveals {}", log::player(controller), log::object(game, card)));
            }
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: cx.source.1,
                paren: false,
                cards: vec![(card, Zone::Library)],
            });
            game.move_to(card, Zone::Hand);
        }
    }
    let mut library = game.player(controller).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(controller).library = library;
    Some(())
}
