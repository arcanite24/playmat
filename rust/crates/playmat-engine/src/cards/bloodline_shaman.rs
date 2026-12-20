//! Bloodline Shaman: "{T}: Choose a creature type. Reveal the top card of your library. If that card is a creature
//! card of the chosen type, put it into your hand. Otherwise, put it into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BloodlineShaman.BloodlineShamanEffect", apply)];

/// Chooses a creature type, reveals the top card of the controller's library, and moves it to hand if it is a
/// creature card of the chosen type, or to the graveyard otherwise.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        let line = format!("{} chosen type: {}", log::object(game, cx.source_id()), chosen);
        log::inform(game, line);
    }
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Creature) && game.has_subtype(card, &chosen) {
        game.move_to(card, Zone::Hand);
    } else {
        game.move_to(card, Zone::Graveyard);
    }
    Some(())
}
