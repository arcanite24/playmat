//! Oath of Lim-Dul: "Whenever you lose life, for each 1 life you lost, sacrifice a permanent other than Oath of
//! Lim-Dul unless you discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OathOfLimDul.OathOfLimDulEffect", apply)];

/// For each 1 life lost (carried on `cx.item.x`), lets the controller discard a card to avoid sacrificing a permanent
/// other than this source.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let name = game.obj(src).name().to_string();
    let message = format!("Discard a card to prevent (sacrifice a permanent other than {name})?");
    let rule = item_rule(game, cx.item);
    for _ in 0..amount {
        let hand = game.player(you).hand.clone();
        if !hand.is_empty() && choose_use(game, d, you, &message)? {
            if let Some(&card) = choose_cards(game, d, you, &hand, &hand, 1, 1, "discard")?.first() {
                if game.obj(card).zone == Zone::Hand {
                    discard_card(game, you, card);
                    game.discarded_cards();
                }
                continue;
            }
        }
        let others: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == you && (id != src || game.obj(id).zcc != zcc))
            .collect();
        if !others.is_empty() {
            if let Some(&perm) = choose_cards(game, d, you, &others, &others, 1, 1, &rule)?.first() {
                if game.obj(perm).zone == Zone::Battlefield {
                    sacrifice(game, perm);
                }
            }
        }
    }
    Some(())
}
