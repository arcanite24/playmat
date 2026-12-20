//! Ajani, Sleeper Agent: "+1: Reveal the top card of your library. If it's a creature or planeswalker card, put it
//! into your hand. Otherwise, you may put it on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AjaniSleeperAgent.AjaniSleeperAgentEffect", apply)];

/// Reveal the top card of your library; creature or planeswalker goes to hand, otherwise offer to put it on the
/// bottom of your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Creature) || game.has_type(card, CardType::Planeswalker) {
        game.move_to(card, Zone::Hand);
    } else {
        let message = format!("Put {} on the bottom of your library?", game.obj(card).name());
        if choose_use(game, d, you, &message)?
            && !put_cards(game, d, you, &[card], crate::card::PutCards::BottomAny)
        {
            return None;
        }
    }
    Some(())
}
