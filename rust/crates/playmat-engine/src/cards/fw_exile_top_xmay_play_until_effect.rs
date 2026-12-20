//! ExileTopXMayPlayUntilEffect: handles the 3-argument `Duration.EndOfGame` overload (Rassilon, the War President).
//! Standard durations (EndOfTurn, UntilEndOfYourNextTurn, UntilYourNextEndStep, WhileControlled) are handled directly
//! by transpile.py and rules.rs before falling back to card handlers.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ExileTopXMayPlayUntilEffect", apply)
        .args(&["int_or_amount", "bool", "one_of:Duration.EndOfGame"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let n = cx.arg_int(0).or_else(|| cx.arg_amount(game, 0)).unwrap_or(0).max(0) as usize;
    let choose_one = cx.args.get(1).is_some_and(|s| s == "true");

    let cards: Vec<ObjId> = game.player(controller).library.iter().take(n).copied().collect();
    if cards.is_empty() {
        return Some(());
    }

    // Match rules.rs: a leaves trigger's exile zone uses the permanent's zone-change count from the battlefield.
    let zone = if cx.item.ability.is_some() && game.obj(cx.source.0).zone != Zone::Battlefield {
        (cx.source.0, cx.source.1.saturating_sub(1))
    } else {
        cx.source
    };

    for c in &cards {
        game.move_to(*c, Zone::Exile);
        if game.obj(*c).zone == Zone::Exile {
            game.obj_mut(*c).exiled_with = Some(zone);
        }
    }

    let mut cards: Vec<ObjId> = cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Exile).collect();
    if choose_one && cards.len() > 1 {
        let rule_text = item_rule(game, cx.item);
        cards = choose_cards(game, d, controller, &cards, &cards, 1, 1, &rule_text)?;
    }

    for c in cards {
        let o = game.obj_mut(c);
        o.may_play = Some((controller, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
    }

    Some(())
}
