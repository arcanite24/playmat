//! Dralnu, Lich Lord: "If damage would be dealt to Dralnu, Lich Lord, sacrifice that many permanents instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "DralnuLichLord.DralnuLichLordReplacementEffect",
    &[EventType::DamagePermanent],
    applies,
    replace_d,
)];

/// Replaces any positive damage (preventable or not) that would be dealt to Dralnu.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent && ev.target == Some(cx.source) && ev.amount > 0
}

/// Has Dralnu's controller sacrifice permanents equal to the damage amount instead.
fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == cx.controller && !game.obj(p).phased_out && !cant_be_sacrificed(game, p)
        })
        .collect();
    let n = (ev.amount.max(0) as usize).min(pool.len());
    if n > 0 {
        let chosen = if n == pool.len() {
            pool
        } else {
            let label = if n == 1 {
                "a permanent to sacrifice".to_string()
            } else {
                format!("{n} permanents to sacrifice")
            };
            choose_cards(game, d, cx.controller, &pool, &pool, n, n, &label)?
        };
        for perm in chosen {
            if game.obj(perm).zone == Zone::Battlefield && !cant_be_sacrificed(game, perm) {
                sacrifice(game, perm);
            }
        }
    }
    Some(true)
}
