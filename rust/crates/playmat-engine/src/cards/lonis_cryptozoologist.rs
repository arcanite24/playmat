//! Lonis, Cryptozoologist: "{T}, Sacrifice X Clues: Target opponent reveals the top X cards of their library. You may
//! put a nonland permanent card with mana value X or less from among them onto the battlefield under your control. That
//! player puts the rest on the bottom of their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LonisCryptozoologist.LonisCryptozoologistEffect", apply)];

/// Reveals the top X cards of target opponent's library, optionally puts a nonland permanent card with mana value X or
/// less from among them onto the battlefield under the controller's control, and puts the rest on the bottom in a
/// random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let x = cx.item.x;
    let mut cards: Vec<ObjId> =
        if x > 0 { game.player(opp).library.iter().take(x as usize).copied().collect() } else { Vec::new() };
    if !cards.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: cards.iter().map(|c| (*c, Zone::Library)).collect(),
        });
    }
    let msg = format!(
        "Put a nonland permanent card with mana value {x} or less from among revealed cards onto the battlefield under your control?"
    );
    if choose_use(game, d, you, &msg)? && !cards.is_empty() {
        let matching: Vec<ObjId> = cards
            .iter()
            .copied()
            .filter(|c| {
                let o = game.obj(*c);
                o.def.is_permanent_card() && !o.is(CardType::Land) && o.def.mana_value() as i32 <= x
            })
            .collect();
        let chosen = choose_cards(game, d, you, &cards, &matching, 1, 1, "")?;
        if let Some(&sel) = chosen.first() {
            cards.retain(|c| *c != sel);
            enter_battlefield(game, d, sel, you, false);
        }
    }
    if !cards.is_empty() && !put_on_library(game, d, opp, &cards, false, false) {
        return None;
    }
    Some(())
}
