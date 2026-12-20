//! Mindleech Mass: "Trample. Whenever Mindleech Mass deals combat damage to a player, you may look at that player's
//! hand. If you do, you may cast a spell from among those cards without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindleechMass.MindleechMassEffect", apply)];

/// Lets the controller look at the damaged player's hand and cast one nonland card from it without paying its mana
/// cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc,
            bare: false,
            cards: hand.clone(),
        });
    }
    let options: Vec<ObjId> = hand.into_iter().filter(|&c| !game.obj(c).is(CardType::Land)).collect();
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
