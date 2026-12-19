//! Eladamri, Korvecdal: "{G}, {T}, Tap two untapped creatures you control: Reveal a card from your hand or the top
//! card of your library. If you reveal a creature card this way, put it onto the battlefield. Activate only during
//! your turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EladamriKorvecdal.EladamriKorvecdalEffect", apply)];

/// Reveals a card from the controller's hand or the top of their library; if it is a creature card, puts it onto the
/// battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can_hand = !game.player(you).hand.is_empty();
    let can_library = !game.player(you).library.is_empty();
    let from_hand = if can_hand && can_library {
        ask_choice_bool(
            game,
            d,
            you,
            "Where do you want to reveal a card from?".into(),
            "from hand",
            "from top of library",
        )?
    } else if can_hand {
        true
    } else if can_library {
        false
    } else {
        return Some(());
    };
    let card = if from_hand {
        let hand = game.player(you).hand.clone();
        choose_cards(game, d, you, &hand, &hand, 1, 1, "")?.first().copied()
    } else {
        game.player(you).library.first().copied()
    };
    let Some(card) = card else { return Some(()) };
    if log::kept(game) {
        let where_from = if from_hand { "hand" } else { "top of library" };
        let line = format!(
            "{} reveals {} from {where_from} ({})",
            log::player(you),
            log::object(game, card),
            game.obj(cx.source_id()).name()
        );
        log::inform(game, line);
    }
    if game.has_type(card, CardType::Creature) {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
