//! Bane Alley Broker: "{T}: Draw a card, then exile a card from your hand face down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BaneAlleyBroker.BaneAlleyBrokerDrawExileEffect", apply)];

/// Draw a card, then exile a card from your hand face down linked to this permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "to exile")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let (src, zcc) = cx.source;
        let o = game.obj_mut(card);
        o.exiled_with = Some((src, zcc));
        o.exiled_face_down = true;
        if !o.token {
            game.exiled_for_source.push((src, zcc, card));
        }
    }
    Some(())
}
