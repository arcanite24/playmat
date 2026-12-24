//! Refraction Trap: "If an opponent cast a red instant or sorcery spell this turn, you may pay {W} rather than pay
//! this spell's mana cost. Prevent the next 3 damage that a source of your choice would deal to you and/or permanents
//! you control this turn. If damage is prevented this way, Refraction Trap deals that much damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("RefractionTrap.RefractionTrapCondition", opponent_cast_red_spell),
    Handler::replacement(
        "RefractionTrap.RefractionTrapPreventDamageEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    )
    .args(&["text", "int"])
    .on_start(start),
];

/// True if an opponent cast a red instant or sorcery spell this turn.
fn opponent_cast_red_spell(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| {
        if s.caster == you {
            return false;
        }
        let o = game.obj(s.card);
        (o.def.is(CardType::Instant) || o.def.is(CardType::Sorcery))
            && game.colors(s.card).contains(&Color::R)
    })
}

/// Keeps target 0 (damage destination) and appends the chosen source at index 1.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out: Vec<(Target, u32)> = cx.targets.iter().take(1).copied().collect();
    out.extend(choose_source_resolving(game, d, cx)?);
    Some(out)
}

fn choose_source_resolving(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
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
    if can.is_empty() {
        return Some(Vec::new());
    }
    let chosen = choose_cards(game, d, cx.controller, &can, &can, 1, 1, "source of your choice")?;
    Some(chosen.into_iter().map(|o| (Target::Obj(o), game.obj(o).zcc)).collect())
}

/// Matches preventable damage from the chosen source to you or a permanent you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || cx.left(game, 3) <= 0 {
        return false;
    }
    let Some((Target::Obj(chosen_src), _)) = cx.targets.get(1) else {
        return false;
    };
    if ev.source != Some(*chosen_src) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| game.obj(t).controller == cx.controller),
        _ => false,
    }
}

/// Prevents up to 3 damage (one-use), then deals that much damage to the spell's target.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let max_prevent = cx.arg_int(1).unwrap_or(3);
    let left = cx.left(game, max_prevent);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, 0);
    if prevented > 0 {
        if let Some(&(target, zcc)) = cx.targets.first() {
            let valid = match target {
                Target::Player(p) => p < game.seats() && !game.player(p).lost,
                Target::Obj(o) => game.obj(o).zone == Zone::Battlefield && game.obj(o).zcc == zcc,
            };
            if valid {
                deal_damage(game, cx.source, target, prevented, false);
            }
        }
    }
    false
}
