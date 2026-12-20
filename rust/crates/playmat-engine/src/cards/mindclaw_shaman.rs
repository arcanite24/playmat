//! Mindclaw Shaman: "When Mindclaw Shaman enters, target opponent reveals their hand. You may cast an instant or
//! sorcery spell from among those cards without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindclawShaman.MindclawShamanEffect", apply)];

/// Reveals target opponent's hand and lets the controller cast one instant or sorcery card from it without paying
/// its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let shown = hand.iter().copied().map(|c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    let options: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| game.obj(c).is(CardType::Instant) || game.obj(c).is(CardType::Sorcery))
        .collect();
    let card = match options.len() {
        0 => return Some(()),
        1 => options[0],
        _ => {
            let rule = item_rule(game, cx.item);
            let Some(c) = choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first().copied() else {
                return Some(());
            };
            c
        }
    };
    let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
    if choose_use(game, d, you, &message)? {
        cast_free(game, d, you, card);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
