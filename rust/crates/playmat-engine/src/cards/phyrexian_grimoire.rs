//! Phyrexian Grimoire: "{4}, {T}: Target opponent chooses one of the top two cards of your graveyard. Exile that
//! card and put the other one into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhyrexianGrimoire.PhyrexianGrimoireEffect", apply)];

/// Target opponent chooses one of the top two cards of the controller's graveyard to exile; the other goes to hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let gy = &game.player(you).graveyard;
    if gy.is_empty() {
        return Some(());
    }
    let mut cards = Vec::with_capacity(2);
    if let Some(&top) = gy.last() {
        cards.push(top);
    }
    if gy.len() >= 2 {
        cards.push(gy[gy.len() - 2]);
    }
    let rule = item_rule(game, cx.item);
    let picked = choose_cards(game, d, opponent, &cards, &cards, 1, 1, &rule)?;
    let Some(&exiled) = picked.first() else { return Some(()) };
    if game.obj(exiled).zone == Zone::Graveyard {
        game.move_to(exiled, Zone::Exile);
    }
    if let Some(other) = cards.into_iter().find(|&c| c != exiled) {
        if game.obj(other).zone == Zone::Graveyard {
            game.move_to(other, Zone::Hand);
        }
    }
    Some(())
}
