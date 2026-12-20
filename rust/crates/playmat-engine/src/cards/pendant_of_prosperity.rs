//! Pendant of Prosperity: "{2}, {T}: Draw a card, then you may put a land card from your hand onto the battlefield.
//! Pendant of Prosperity's owner draws a card, then that player may put a land card from their hand onto the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PendantOfProsperity.PendantOfProsperityEffect", apply)
    .effects(&["new PutCardFromHandOntoBattlefieldEffect(StaticFilters.FILTER_CARD_LAND_A)"])];

/// Controller draws a card and may put a land from hand onto the battlefield, then the Pendant's owner (if it is
/// still on the battlefield) draws a card and may put a land from hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    cx.run(game, d, &cx.effects[..1]);
    if d.stopped() {
        return None;
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let owner = game.obj(cx.source_id()).owner;
    draw(game, owner, 1);
    if !choose_use(game, d, owner, "Put a land into play from your hand?")? {
        return Some(());
    }
    let hand = game.player(owner).hand.clone();
    let lands: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
    let chosen = choose_cards(game, d, owner, &hand, &lands, 0, 1, "a land card")?;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            put_onto_battlefield(game, d, c, owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
