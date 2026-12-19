//! Acolyte's Reward: "Prevent the next X damage that would be dealt to target creature this turn, where X is your
//! devotion to white. If damage is prevented this way, Acolyte's Reward deals that much damage to any target."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AcolytesReward.AcolytesRewardEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// Saves target 0 (the protected creature) and target 1 (the damage recipient, read from `game.resolving_item`
/// because `resolve_static` only forwards `legal.first()`), and initializes the shield to white devotion.
fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx.targets.iter().take(1).copied().collect();
    if out.is_empty() {
        return Some(out);
    }
    if let Some(item) = game.resolving_item.as_ref() {
        if let Some(&t2) = item.targets.get(1).and_then(|v| v.first()) {
            let saved_zcc = item.target_zcc.get(1).and_then(|v| v.first()).copied().unwrap_or(0);
            let ok = match t2 {
                Target::Obj(o) => game.obj(o).zone == Zone::Battlefield && game.obj(o).zcc == saved_zcc,
                Target::Player(p) => !game.player(p).lost,
            };
            if ok {
                out.push((t2, saved_zcc));
            }
        }
    }
    let x = devotion(game, cx.controller, Color::W) as i32;
    cx.set_left(game, x);
    Some(out)
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.kind == EventType::DamagePermanent
        && cx.left(game, 0) > 0
        && cx.target_obj(game, 0).is_some_and(|t| game.obj(t).zone == Zone::Battlefield && ev.target == Some(t))
}

/// Prevents up to the remaining shield and deals that much damage from this spell to the second target.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 0);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        if let Some(o) = cx.target_obj(game, 1).filter(|&o| game.obj(o).zone == Zone::Battlefield) {
            deal_damage(game, cx.source, Target::Obj(o), prevented, false);
        } else if let Some(p) = cx.target_player(1) {
            deal_damage(game, cx.source, Target::Player(p), prevented, false);
        }
    }
    false
}
