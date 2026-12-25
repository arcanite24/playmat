//! Soul Immolation: "As an additional cost to cast this spell, blight X. X can't be greater than the greatest
//! toughness among creatures you control. Soul Immolation deals X damage to each opponent and each creature they
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("SoulImmolation.SoulImmolationCost", can_pay, pay)];

fn can_pay(_game: &Game, _cx: &PayCostCx) -> bool {
    true
}

fn max_toughness(game: &Game, seat: Seat) -> i32 {
    game.battlefield
        .iter()
        .copied()
        .filter(|&c| !game.obj(c).phased_out && game.obj(c).controller == seat && game.has_type(c, CardType::Creature))
        .map(|c| game.power_toughness(c).1)
        .max()
        .unwrap_or(0)
        .max(0)
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let max_t = max_toughness(game, cx.seat);
    let x = if max_t <= 0 {
        0
    } else {
        let q = Query::Amount { min: 0, max: max_t };
        loop {
            match ask(game, d, cx.seat, &q) {
                Answer::Int(n) if (0..=max_t).contains(&n) => break n,
                Answer::Bool(false) => return Some(false),
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    // Match BlightCost.doBlight: amount < 1 or no creature that can have -1/-1 counters returns paid = false.
    if x < 1 {
        return Some(false);
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| {
            !game.obj(c).phased_out
                && game.obj(c).controller == cx.seat
                && game.has_type(c, CardType::Creature)
                && !cant_have_counters(game, c, "-1/-1")
        })
        .collect();
    if creatures.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &creatures, &creatures, 1, 1, "creature to blight")?;
    let Some(&target) = chosen.first() else {
        return Some(false);
    };
    let n = counters_to_add(game, target, "-1/-1", x, Some(cx.seat), false);
    game.obj_mut(target).add_counters("-1/-1", n);
    counters_put_triggers(game, target, "-1/-1", n, Some(cx.seat));
    if let Some(top) = Arc::make_mut(&mut game.stack).last_mut().filter(|t| t.card == cx.source) {
        top.x = x;
    }
    Some(true)
}
