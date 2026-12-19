//! Worldgorger Dragon: "When Worldgorger Dragon enters, exile all other permanents you control. When Worldgorger
//! Dragon leaves the battlefield, return the exiled cards to the battlefield under their owners' control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WorldgorgerDragon.WorldgorgerDragonEntersEffect", enters),
    Handler::effect("WorldgorgerDragon.WorldgorgerDragonLeavesEffect", leaves),
];

/// Exiles all other permanents the controller controls into this source's exile zone.
fn enters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let you = cx.controller();
    let exiled: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && o != src && game.obj(o).controller == you)
        .collect();
    for o in exiled {
        game.move_to(o, Zone::Exile);
        game.exiled_for_source.push((src, zcc, o));
    }
    Some(())
}

/// Returns non-token cards still in this source's exile zone to the battlefield under their owners' control.
fn leaves(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let exiled: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(s, z, c)| {
            *s == src && (*z == zcc || *z + 1 == zcc) && game.obj(*c).zone == Zone::Exile && !game.obj(*c).token
        })
        .map(|(_, _, c)| *c)
        .collect();
    let mut owners: Vec<Seat> = Vec::new();
    for c in &exiled {
        let owner = game.obj(*c).owner;
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }
    for owner in owners {
        let cards: Vec<ObjId> = exiled.iter().copied().filter(|c| game.obj(*c).owner == owner).collect();
        if !put_cards(game, d, owner, &cards, crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
