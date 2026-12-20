//! Planebound Accomplice: "{R}: You may put a planeswalker card from your hand onto the battlefield. Sacrifice it at
//! the beginning of the next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlaneboundAccomplice.PlaneboundAccompliceEffect", apply)];

/// Optionally puts a planeswalker card from hand onto the battlefield and schedules a delayed trigger to sacrifice it
/// at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Put a planeswalker card from your hand onto the battlefield?")? {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .player(you)
        .hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Planeswalker))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let picked = choose_cards(game, d, you, &candidates, &candidates, 1, 1, &rule)?;
    let Some(&card) = picked.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let card_name = game.obj(card).name().to_string();
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    let delayed = Delayed {
        rule: format!("At the beginning of the next end step, sacrifice {card_name}."),
        sacrifice: vec![(card, zcc)],
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
