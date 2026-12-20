//! Nebuchadnezzar: "{X}, {T}: Choose a card name. Target opponent reveals X cards at random from their hand. Then
//! that player discards all cards with that name revealed this way. Activate only during your turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Nebuchadnezzar.NebuchadnezzarEffect", apply)];

/// Reveals X distinct random cards from the targeted opponent's hand, then has them discard each revealed card with
/// the chosen card name.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(name) = game.obj(cx.source_id()).chosen_name.clone() else { return Some(()) };
    if name.is_empty() {
        return Some(());
    }
    let mut x = cx.item.x;
    if x <= 0 || game.player(opp).hand.is_empty() {
        return Some(());
    }
    let mut pool = game.player(opp).hand.clone();
    let mut revealed = Vec::new();
    while x > 0 && !pool.is_empty() {
        let idx = if pool.len() > 1 { game.rng.next_int_bound(pool.len() as i32) as usize } else { 0 };
        revealed.push(pool.remove(idx));
        x -= 1;
    }
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: revealed.iter().map(|&c| (c, Zone::Hand)).collect(),
    });
    let mut discarded = false;
    for c in revealed {
        if game.obj(c).zone == Zone::Hand && game.obj(c).def.name == name {
            discard_card(game, opp, c);
            discarded = true;
        }
    }
    if discarded {
        game.discarded_cards();
    }
    Some(())
}
