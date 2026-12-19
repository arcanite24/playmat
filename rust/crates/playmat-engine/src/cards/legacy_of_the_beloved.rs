//! Legacy of the Beloved: "As an additional cost to cast this spell, sacrifice a creature. Search your library for up
//! to two creature cards that each have a lower mana value than the sacrificed creature's mana value, reveal them, put
//! them onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LegacyOfTheBeloved.LegacyOfTheBelovedEffect", apply)];

/// Searches the controller's library for up to two creature cards with mana value strictly less than the sacrificed
/// creature's, reveals them, puts them onto the battlefield, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let mv = cx.item.sacrificed_stats[2];
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Mv { cmp: Cmp::FewerThan, n: mv }]);
    let found = search_library(game, d, you, &filter, 0, 2, cx.source_id())?;
    if !found.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = found.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
        if !put_cards(game, d, you, &found, crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
