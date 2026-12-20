//! Lat-Nam's Legacy: "Shuffle a card from your hand into your library. If you do, draw two cards at the beginning of
//! the next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LatNamsLegacy.LatNamsLegacyEffect", apply)];

/// Chooses a card in hand, moves it into the library and shuffles, and if it moved queues a delayed upkeep draw trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "card to shuffle into your library")?;
    let Some(&card) = chosen.first() else { return Some(()) };
    to_library(game, card, true);
    let successful = game.obj(card).zone == Zone::Library;
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    if successful {
        let delayed = Delayed {
            rule: "Draw two cards at the beginning of the next turn's upkeep.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::DrawCardSourceControllerEffect {
                amount: crate::card::Amount::Fixed(2),
            }],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_upkeep
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
