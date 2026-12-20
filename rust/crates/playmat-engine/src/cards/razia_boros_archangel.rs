//! Razia, Boros Archangel: "Flying, vigilance, haste.
//! {T}: The next 3 damage that would be dealt to target creature you control this turn is dealt to another target
//! creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "RaziaBorosArchangel.RaziaBorosArchangelEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration", "int"])
.on_start(start)];

/// Captures both targets of Razia's activated ability: index 0 is the protected creature (`cx.targets`), index 1 is
/// the destination creature from the resolving stack item (`game.resolving_item`).
fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx.targets.iter().take(1).copied().collect();
    if let Some(item) = game.resolving_item.as_ref() {
        if let (Some(ts), Some(zs)) = (item.targets.get(1), item.target_zcc.get(1)) {
            if let (Some(t), Some(z)) = (ts.first(), zs.first()) {
                out.push((*t, *z));
            }
        }
    }
    Some(out)
}

/// Damage that would be dealt to target 0 while shield remains and target 1 is still that permanent on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let initial = cx.arg_int(1).unwrap_or(0);
    if cx.left(game, initial) <= 0 {
        return false;
    }
    let Some(from) = cx.target_obj(game, 0) else { return false };
    if ev.target != Some(from) {
        return false;
    }
    cx.target_obj(game, 1).is_some_and(|to| game.obj(to).zone == Zone::Battlefield)
}

/// Redirects up to the remaining shield amount to target 1 and leaves any excess on the original target.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let initial = cx.arg_int(1).unwrap_or(0);
    let left = cx.left(game, initial);
    let Some(to) = cx.target_obj(game, 1).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    let redir = ev.amount.min(left).max(0);
    if redir <= 0 {
        return false;
    }
    let mut redir_ev = ev.clone();
    redir_ev.amount = redir;
    redirect_damage(game, &redir_ev, to);
    ev.amount -= redir;
    cx.set_left(game, left - redir);
    ev.amount <= 0
}
