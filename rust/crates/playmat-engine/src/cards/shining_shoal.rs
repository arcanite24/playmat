//! Shining Shoal: "You may exile a white card with mana value X from your hand rather than pay this spell's mana
//! cost. The next X damage that a source of your choice would deal to you and/or creatures you control this turn is
//! dealt to any target instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ShiningShoal.ShiningShoalRedirectDamageTargetEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["text", "amount"])
.on_start(start)];

/// Records X as the remaining redirection shield, preserves the redirect target, and chooses a source.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    let amount = cx
        .args
        .get(1)
        .and_then(|s| serde_json::from_str::<crate::card::Amount>(s).ok())
        .map_or(x, |a| game.value(&a, cx.controller, cx.source, x));
    cx.set_left(game, amount);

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

/// Applies to preventable damage from the chosen source to you or a creature you control while shield remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || cx.left(game, 0) <= 0 {
        return false;
    }
    let Some((Target::Obj(chosen_src), zcc)) = cx.targets.get(1) else {
        return false;
    };
    if ev.source != Some(*chosen_src) || game.obj(*chosen_src).zcc != *zcc {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev
            .target
            .is_some_and(|t| {
                game.obj(t).zone == Zone::Battlefield
                    && game.obj(t).controller == cx.controller
                    && game.has_type(t, CardType::Creature)
            }),
        _ => false,
    }
}

/// Redirects up to the remaining X damage to the spell's chosen target.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 0);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        let target = cx
            .target_obj(game, 0)
            .filter(|&o| game.obj(o).zone == Zone::Battlefield)
            .map(Target::Obj)
            .or_else(|| cx.target_player(0).map(Target::Player));
        if let Some(to) = target {
            if let Some(src) = ev.source {
                deal_damage(game, src, to, prevented, ev.combat);
            }
        }
    }
    false
}
