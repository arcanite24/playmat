//! Genesis of the Daleks (chapter IV): "Target opponent faces a villainous choice -- Destroy all Dalek creatures and
//! each of your opponents loses life equal to the total power of Daleks that died this turn, or destroy all non-Dalek
//! creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "GenesisOfTheDaleks.GenesisOfTheDaleksEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let msg = "Villainous choice: Destroy all Daleks and opponents lose life equal to total power of Daleks that died this turn (Yes), or destroy all non-Dalek creatures (No)?";
    let chose_first = choose_use(game, d, opp, msg)?;
    if chose_first {
        let already_died: Vec<(ObjId, u32)> = game
            .watch
            .left_battlefield
            .iter()
            .filter(|l| l.died && l.subtypes.iter().any(|s| s == "Dalek"))
            .map(|l| (l.id, l.zcc))
            .collect();
        let prior_power: i32 = already_died
            .iter()
            .map(|&(id, _)| {
                let o = game.obj(id);
                o.lki_def.as_ref().map_or(o.def.power, |def| def.power)
            })
            .sum();
        let daleks: Vec<(ObjId, u32, i32)> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.has_type(id, CardType::Creature) && game.has_subtype(id, "Dalek"))
            .map(|id| (id, game.obj(id).zcc, game.power_toughness(id).0))
            .collect();
        for &(id, _, _) in &daleks {
            destroy(game, id);
        }
        let mut total_power = prior_power;
        for (id, zcc, power) in daleks {
            if !already_died.contains(&(id, zcc))
                && game
                    .watch
                    .left_battlefield
                    .iter()
                    .any(|l| l.id == id && l.zcc == zcc && l.died)
            {
                total_power += power;
            }
        }
        if total_power > 0 {
            for p in 0..game.seats() {
                if p != you && !game.player(p).lost {
                    lose_life_by(game, p, total_power, Some(cx.source_id()), false);
                }
            }
        }
    } else {
        let non_daleks: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.has_type(id, CardType::Creature) && !game.has_subtype(id, "Dalek"))
            .collect();
        for id in non_daleks {
            destroy(game, id);
        }
    }
    Some(())
}
