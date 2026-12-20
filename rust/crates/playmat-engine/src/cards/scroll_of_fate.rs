//! Scroll of Fate: "{T}: Manifest a card from your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScrollOfFate.ScrollOfFateEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "")?;
    if !chosen.is_empty() {
        manifest(game, d, you, &chosen, false);
    }
    Some(())
}
