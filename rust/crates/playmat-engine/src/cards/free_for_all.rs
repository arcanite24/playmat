//! Free-for-All:
//! "When Free-for-All enters, exile all creatures face down.
//! At the beginning of each player's upkeep, that player chooses a card exiled with Free-for-All at random and puts
//! it onto the battlefield.
//! When Free-for-All leaves the battlefield, put all cards exiled with it into their owners' graveyards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FreeForAll.FreeForAllExileAllEffect", exile_all),
    Handler::effect("FreeForAll.FreeForAllReturnFromExileEffect", return_random),
];

/// Exiles all creatures on the battlefield face down in this source's exile zone.
fn exile_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|id| game.has_type(*id, CardType::Creature)).collect();
    for c in creatures {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
            game.exiled_for_source.push((src, zcc, c));
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.face_down = true;
        }
    }
    Some(())
}

/// The active player puts a card exiled with this source at random onto the battlefield under their control.
fn return_random(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let (src, zcc) = cx.source;
    let mut exiled: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src
            && (z == zcc || z + 1 == zcc)
            && game.obj(c).zone == Zone::Exile
            && !game.obj(c).token
            && !exiled.contains(&c)
        {
            exiled.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
            && !game.obj(c).token
            && !exiled.contains(&c)
        {
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let idx = if exiled.len() > 1 { game.rng.next_int_bound(exiled.len() as i32) as usize } else { 0 };
    let card = exiled[idx];
    game.obj_mut(card).face_down = false;
    put_onto_battlefield(game, d, card, player);
    Some(())
}
