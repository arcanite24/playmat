//! Nova Pentacle: "{3}, {T}: The next time a source of your choice would deal damage to you this turn, that damage
//! is dealt to target creature of an opponent's choice instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "NovaPentacle.NovaPentacleEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(start)];

/// Stores `[target_creature, chosen_source]` in `cx.targets`.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let dest = cx.targets.first().copied();
    let chosen = choose_source(game, d, cx)?;
    let (Some(dest), Some(src)) = (dest, chosen.into_iter().next()) else {
        return Some(Vec::new());
    };
    Some(vec![dest, src])
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePlayer || ev.player != cx.controller || cx.left(game, 1) <= 0 {
        return false;
    }
    let Some((Target::Obj(src), src_zcc)) = cx.targets.get(1) else {
        return false;
    };
    if ev.source != Some(*src) || game.obj(*src).zcc != *src_zcc {
        return false;
    }
    cx.target_obj(game, 0).is_some_and(|dest| game.obj(dest).zone == Zone::Battlefield)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(dest) = cx.target_obj(game, 0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return false;
    };
    cx.set_left(game, 0);
    redirect_damage(game, ev, dest);
    true
}
