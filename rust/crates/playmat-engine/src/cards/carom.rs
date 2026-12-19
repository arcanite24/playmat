//! Carom: "The next 1 damage that would be dealt to target creature this turn is dealt to another target creature
//! instead. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Carom.CaromEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration", "amount"])
.on_start(start)];

/// Captures both the creature to redirect from (target 0) and the creature to redirect to (target 1).
fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    if let Some(&first) = cx.targets.first() {
        out.push(first);
    }
    if let Some(Target::Obj(to)) =
        game.resolving_item.as_ref().and_then(|i| i.targets.get(1)?.first().copied())
    {
        out.push((Target::Obj(to), game.obj(to).zcc));
    }
    Some(out)
}

fn redirect_amount(cx: &StaticCx) -> i32 {
    cx.args.get(1).and_then(|a| java_int(a)).unwrap_or(1)
}

/// Applies to damage to the first target creature while the second target creature is still that permanent.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, redirect_amount(cx)) <= 0 || ev.kind != EventType::DamagePermanent || ev.amount <= 0 {
        return false;
    }
    cx.target_obj(game, 0).is_some_and(|from| ev.target == Some(from))
        && cx.target_obj(game, 1).is_some_and(|to| game.obj(to).zone == Zone::Battlefield)
}

/// Redirects up to the shield amount of damage to the second target creature and consumes the one-shot shield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(to) = cx.target_obj(game, 1).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    let left = cx.left(game, redirect_amount(cx));
    let redirect = ev.amount.min(left).max(0);
    cx.set_left(game, 0);
    if redirect <= 0 {
        return false;
    }
    let mut redir_ev = ev.clone();
    redir_ev.amount = redirect;
    redirect_damage(game, &redir_ev, to);
    if redirect >= ev.amount {
        true
    } else {
        ev.amount -= redirect;
        false
    }
}
