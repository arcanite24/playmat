//! Birthing Pod: "{1}{G/P}, {T}, Sacrifice a creature: Search your library for a creature card with mana value equal
//! to 1 plus the sacrificed creature's mana value, put that card onto the battlefield, then shuffle. Activate only as
//! a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BirthingPod.BirthingPodEffect", apply)];

/// Searches the controller's library for a creature card with mana value equal to 1 plus the sacrificed creature's
/// mana value, puts it onto the battlefield, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let controller = cx.controller();
    let target_mv = cx.item.sacrificed_stats[2] + 1;
    let filter = crate::card::Filter(vec![
        crate::card::Pred::Type { t: CardType::Creature },
        crate::card::Pred::Mv { cmp: crate::card::Cmp::EqualTo, n: target_mv },
    ]);
    let found = search_library(game, d, controller, &filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        put_onto_battlefield(game, d, card, controller);
    }
    let mut library = game.player(controller).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(controller).library = library;
    Some(())
}
