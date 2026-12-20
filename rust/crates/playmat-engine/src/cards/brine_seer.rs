//! Brine Seer: "{2}{U}, {T}: Reveal any number of blue cards in your hand. Counter target spell unless its controller
//! pays {1} for each card revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrineSeer.BrineSeerEffect", apply)];

/// Reveals any number of blue cards from the controller's hand, then counters target spell unless its controller pays
/// {1} for each card revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let possible: Vec<ObjId> =
        game.player(controller).hand.iter().copied().filter(|c| game.colors(*c).contains(&Color::U)).collect();
    let chosen = if possible.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, controller, &possible, 0, possible.len())?
    };
    if !chosen.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = chosen.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    let e = EffectDef::CounterUnlessPaysEffect {
        cost: Vec::new(),
        generic: Some(Amount::Fixed(chosen.len() as i32)),
        exile: false,
        if_they_do: Vec::new(),
    };
    cx.run(game, d, &[e]);
    Some(())
}
