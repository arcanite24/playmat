//! `ReturnToHandChosenPermanentEffect`: the targeted player chooses matching permanents they control and
//! returns them to their owners' hands.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ReturnToHandChosenPermanentEffect", apply).args(&["filter", "int"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let number = cx.arg_int(1).unwrap_or(1).max(0) as usize;
    if number == 0 {
        return Some(());
    }
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.filter_matches(filter, player, Some(cx.source_id()), id))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let count = number.min(possible.len());
    let rule = if count == 1 {
        "Return a permanent you control to its owner's hand.".to_string()
    } else {
        format!("Return {count} permanents you control to their owner's hand.")
    };
    let chosen = choose_cards(game, d, player, &possible, &possible, count, count, &rule)?;
    let prev = std::mem::replace(&mut game.lookback, game.battlefield.iter().copied().collect());
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Hand);
        }
    }
    game.lookback = prev;
    Some(())
}
