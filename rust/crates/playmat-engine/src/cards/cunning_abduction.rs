//! Cunning Abduction: "Target opponent reveals their hand. You choose a nonland card from that player's hand and exile
//! it. You may cast that card for as long as it remains exiled, and you may spend mana as though it were mana of any
//! color to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CunningAbduction.CunningAbductionExileEffect", apply)];

/// Reveals the targeted opponent's hand, exiles a chosen nonland card from it, and allows the controller to cast that
/// card for as long as it remains exiled while spending mana as though it were mana of any color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(opponent).hand.clone();
    if !hand.is_empty() {
        let cards: Vec<(ObjId, Zone)> = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
    }
    let nonlands: Vec<ObjId> = hand.iter().copied().filter(|&c| !game.obj(c).def.is(CardType::Land)).collect();
    if nonlands.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &nonlands, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = true;
        o.cast_only = true;
    }
    Some(())
}
