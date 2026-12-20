//! Occult Epiphany: "Draw X cards, then discard X cards. Create a 1/1 white Spirit creature token with flying for each
//! card type among cards discarded this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("OccultEpiphany.OccultEpiphanyEffect", apply).tokens(&["SpiritWhiteToken"])];

/// Draws X cards, discards X cards, and creates a 1/1 white Spirit token with flying for each distinct card type among
/// the discarded cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x < 1 || game.player(you).lost {
        return Some(());
    }
    draw(game, you, x as usize);
    let discarded = discard(game, d, you, x);
    if d.stopped() {
        return None;
    }
    let mut seen_types: Vec<CardType> = Vec::new();
    for c in discarded {
        for &t in &game.obj(c).def.types {
            if !seen_types.contains(&t) {
                seen_types.push(t);
            }
        }
    }
    let count = seen_types.len() as i32;
    if count > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
