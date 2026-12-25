//! Kozilek, the Great Distortion: "Discard a card with mana value X: Counter target spell with mana value X."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("KozilekTheGreatDistortion.KozilekDiscardCost", can_pay, pay)];

fn spell_mv(game: &Game, spell: ObjId) -> i32 {
    let c = game.obj(spell).def.printed();
    let x = game.stack.iter().find(|i| i.card == spell && i.ability.is_none()).map_or(0, |i| i.x);
    c.mana_value() as i32 + x * c.x as i32
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let stack_mvs: Vec<i32> = game
        .stack
        .iter()
        .filter(|i| i.ability.is_none() && i.delayed.is_none())
        .map(|i| spell_mv(game, i.card))
        .collect();
    if stack_mvs.is_empty() {
        return false;
    }
    game.player(cx.seat).hand.iter().any(|&c| stack_mvs.contains(&(game.obj(c).def.mana_value() as i32)))
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(spell) = game.stack.last().and_then(|t| t.targets.first()).and_then(|g| g.first()).and_then(|t| {
        if let Target::Obj(o) = t {
            Some(*o)
        } else {
            None
        }
    }) else {
        return Some(false);
    };
    let target_mv = spell_mv(game, spell);
    let cands: Vec<ObjId> = game
        .player(cx.seat)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.mana_value() as i32 == target_mv)
        .collect();
    if cands.is_empty() {
        return Some(false);
    }
    // Include "discard" so `choose_cards` matches Java's `ability.getRule(true)` feel-bad check and does not
    // auto-choose a single matching card in hand.
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &cands,
        &cands,
        1,
        1,
        &format!("discard a card with mana value of {target_mv}"),
    )?;
    let Some(&card) = chosen.first() else { return Some(false) };
    if game.obj(card).zone != Zone::Hand {
        return Some(false);
    }
    discard_card(game, cx.seat, card);
    game.discarded_cards();
    Some(true)
}
