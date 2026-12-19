//! Builder's Bane: "Destroy X target artifacts. Builder's Bane deals damage to each player equal to the number of
//! artifacts they controlled put into a graveyard this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BuildersBane.BuildersBaneEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut destroyed: std::collections::BTreeMap<Seat, i32> = std::collections::BTreeMap::new();
    for id in cx.objs(0) {
        if game.obj(id).zone != Zone::Battlefield {
            continue;
        }
        let controller = game.obj(id).controller;
        let zcc_before = game.obj(id).zcc;
        destroy(game, id);
        if game.obj(id).zcc == zcc_before + 1 && game.obj(id).zone == Zone::Graveyard {
            *destroyed.entry(controller).or_insert(0) += 1;
        }
    }
    for (seat, dmg) in destroyed {
        deal_damage(game, cx.source_id(), Target::Player(seat), dmg, false);
    }
    Some(())
}
