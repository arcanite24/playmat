//! Hide in Plain Sight: "Look at the top five cards of your library, cloak two of them, and put the rest on the bottom
//! of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HideInPlainSight.HideInPlainSightEffect", apply)];

/// Looks at the top five cards of the controller's library, lets them choose two to cloak onto the battlefield, and
/// puts the remaining cards on the bottom of their library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let (source, zcc) = cx.source;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source,
        zcc,
        bare: false,
        cards: cards.clone(),
    });
    let pick = cards.len().min(2);
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &cards, &cards, pick, pick, &rule)?;
    let rest: Vec<ObjId> = cards.iter().copied().filter(|c| !chosen.contains(c)).collect();
    if !chosen.is_empty() {
        manifest(game, d, you, &chosen, true);
        if d.stopped() {
            return None;
        }
    }
    if !rest.is_empty() && !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
