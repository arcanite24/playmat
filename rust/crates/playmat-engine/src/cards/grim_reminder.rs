//! Grim Reminder: "Search your library for a nonland card, reveal it, and shuffle. Each opponent who cast a card
//! this turn with the same name as that card loses 6 life. {B}{B}: Return Grim Reminder from your graveyard to your
//! hand. Activate only during your upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrimReminder.GrimReminderEffect", apply)];

/// Searches the controller's library for a nonland card and reveals it; matching XMage's GrimReminderWatcher, every
/// player who cast a spell this turn with the same name loses 6 life. Then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::of(vec![Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) }]);
    let found = search_library(game, d, you, &filter, 1, 1, src)?;
    if let Some(&card) = found.first() {
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        let name = game.obj(card).name().to_string();
        let mut seen: Vec<Seat> = Vec::new();
        for s in &game.watch.spells {
            if game.obj(s.card).name() == name && !seen.contains(&s.caster) {
                seen.push(s.caster);
            }
        }
        for seat in seen {
            if !game.player(seat).lost {
                lose_life(game, seat, 6);
            }
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
