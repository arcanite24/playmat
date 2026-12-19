//! Reap the Past: "Return X cards at random from your graveyard to your hand. Exile Reap the Past."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReapThePast.ReapThePastEffect", apply)];

/// Returns X cards chosen uniformly at random (removing random extras while size > X, matching Java) from your
/// graveyard to your hand, then exiles Reap the Past.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    let mut cards = game.player(you).graveyard.clone();
    while cards.len() > x {
        let idx = if cards.len() > 1 { game.rng.next_int_bound(cards.len() as i32) as usize } else { 0 };
        cards.remove(idx);
    }
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    cx.run(game, d, &[EffectDef::ExileSpellEffect]);
    Some(())
}
