//! Karn Liberated: "+4: Target player exiles a card from their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KarnLiberated.KarnPlayerExileEffect", apply)];

/// Target player chooses a card from their hand and exiles it to this planeswalker's exile zone.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if game.obj(src).zcc != zcc {
        return Some(());
    }
    let Some(player) = cx.player(0) else { return Some(()) };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, player, &hand, &hand, 1, 1, &rule)?;
    for card in chosen {
        if game.obj(card).zone == Zone::Hand {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                game.obj_mut(card).exiled_with = Some(cx.source);
                game.exiled_for_source.push((src, zcc, card));
            }
        }
    }
    Some(())
}
