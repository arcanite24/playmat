//! Kor Chant: "All damage that would be dealt this turn to target creature you control by a source of your choice is
//! dealt to another target creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KorChant.KorChantEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// `init`: stores `[target0 (controlled creature), target1 (other creature), chosen source]` in `cx.targets`.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let first = cx.targets.first().copied();
    let second = game.resolving_item.as_ref().and_then(|i| {
        let t = *i.targets.get(1)?.first()?;
        let zcc = *i.target_zcc.get(1)?.first()?;
        Some((t, zcc))
    });
    let chosen = choose_source_resolving(game, d, cx)?;
    let (Some(first), Some(second), Some(src)) = (first, second, chosen.into_iter().next()) else {
        return Some(Vec::new());
    };
    Some(vec![first, second, src])
}

/// `TargetSource.choose` with this spell (still on Java's stack while resolving, `game.resolving`) included.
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

/// Damage to target 0 from the chosen source (index 2), while target 1 (destination) is still on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let (Some((Target::Obj(from), from_zcc)), Some((Target::Obj(src), src_zcc))) =
        (cx.targets.first(), cx.targets.get(2))
    else {
        return false;
    };
    ev.kind == EventType::DamagePermanent
        && ev.target == Some(*from)
        && game.obj(*from).zcc == *from_zcc
        && ev.source == Some(*src)
        && game.obj(*src).zcc == *src_zcc
        && cx.target_obj(game, 1).is_some_and(|dest| game.obj(dest).zone == Zone::Battlefield)
}

/// Redirect all of that damage to the second targeted creature.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(dest) = cx.target_obj(game, 1).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    redirect_damage(game, ev, dest);
    true
}
