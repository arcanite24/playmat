//! Martyr's Bond: "Whenever Martyr's Bond or another nonland permanent you control is put into a graveyard from the
//! battlefield, each opponent sacrifices a permanent that shares a card type with it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "MartyrsBond.MartyrsBondTriggeredAbility",
        "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new MartyrsBondEffect(), false, StaticFilters.FILTER_CONTROLLED_PERMANENT_NON_LAND, true)",
        any_batch,
    ),
    Handler::effect("MartyrsBond.MartyrsBondEffect", each_opponent_sacrifices),
];

fn each_opponent_sacrifices(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some((died, _)) = cx.item.died else { return Some(()) };
    let types = game.obj(died).def.types.clone();
    if types.is_empty() {
        return Some(());
    }
    let seats = game.seats();
    let mut to_sac: Vec<ObjId> = Vec::new();
    for offset in 1..seats {
        let opp = (you + offset) % seats;
        if game.player(opp).lost {
            continue;
        }
        let cands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                game.obj(id).controller == opp && types.iter().any(|t| game.has_type(id, *t))
            })
            .collect();
        if cands.is_empty() {
            continue;
        }
        let chosen = pick_objects(game, d, opp, &cands, 1, 1)?;
        if let Some(&p) = chosen.first() {
            to_sac.push(p);
        }
    }
    for id in to_sac {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }
    Some(())
}
