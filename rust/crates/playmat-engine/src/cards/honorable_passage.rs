//! Honorable Passage: "The next time a source of your choice would deal damage to any target this turn, prevent
//! that damage. If damage from a red source is prevented this way, Honorable Passage deals that much damage to the
//! source's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HonorablePassage.HonorablePassageEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// Keeps the spell's target first, then "a source of your choice" (`TargetSource.choose`), including the resolving
/// spell itself as Java does.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx.targets.iter().take(1).copied().collect();
    let mut can: Vec<ObjId> = game.stack.iter().filter(|i| i.ability.is_none()).map(|i| i.card).collect();
    if let Some((at, card)) = game.resolving {
        if !can.contains(&card) {
            can.insert(at.min(can.len()), card);
        }
    }
    can.extend(game.battlefield.iter().copied());
    for p in 0..game.seats() {
        can.extend(game.player(p).graveyard.iter().copied());
    }
    can.extend(game.exile.iter().copied());
    can.dedup();
    if !can.is_empty() {
        let chosen = choose_cards(game, d, cx.controller, &can, &can, 1, 1, "source of your choice")?;
        out.extend(chosen.into_iter().map(|o| (Target::Obj(o), game.obj(o).zcc)));
    }
    Some(out)
}

/// Matches the next preventable damage from the chosen source to the chosen target this turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let (Some((target, target_zcc)), Some((Target::Obj(src), src_zcc))) = (cx.targets.first(), cx.targets.get(1))
    else {
        return false;
    };
    let target_ok = match (target, ev.kind, ev.target) {
        (Target::Player(p), EventType::DamagePlayer, _) => ev.player == *p,
        (Target::Obj(o), EventType::DamagePermanent, Some(to)) => to == *o && game.obj(*o).zcc == *target_zcc,
        _ => false,
    };
    cx.preventable(ev, false)
        && cx.left(game, 1) > 0
        && target_ok
        && ev.source == Some(*src)
        && game.obj(*src).zcc == *src_zcc
}

/// Prevents the damage; if the source is red, deals that much damage from Honorable Passage to the source's
/// controller.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let damage = ev.amount;
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(src) = ev.source {
            if game.colors(src).contains(&Color::R) {
                let controller = game
                    .stack
                    .iter()
                    .find(|i| i.card == src && i.ability.is_none())
                    .map_or(game.obj(src).controller, |i| i.controller);
                deal_damage(game, cx.source, Target::Player(controller), damage, false);
            }
        }
        cx.set_left(game, 0);
    }
    false
}
