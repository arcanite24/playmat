//! `GetTicketCountersControllerEffect`: the ability's controller gets ticket counters (`{TK}`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GetTicketCountersControllerEffect", apply).args(&["int_or_amount"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let seat = cx.controller();
    let mut amount = cx.arg_int(0).or_else(|| cx.arg_amount(game, 0)).unwrap_or(0);
    if amount <= 0 {
        return Some(());
    }
    if any_replacement(game, EventType::AddCounters) {
        let mut ev = Event {
            target: None,
            amount,
            counter: Some("ticket".to_string()),
            ..Event::new(EventType::AddCounters, seat)
        };
        if replace_event(game, &mut ev, 0) {
            return Some(());
        }
        amount = ev.amount.max(0);
    }
    if amount <= 0 {
        return Some(());
    }
    let counters = &mut game.player_mut(seat).counters;
    match counters.iter_mut().find(|(c, _)| c == "ticket") {
        Some((_, k)) => *k += amount,
        None => counters.push(("ticket".to_string(), amount)),
    }
    Some(())
}
