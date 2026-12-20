//! Stench of Evil: "Destroy all Plains. For each land destroyed this way, Stench of Evil deals 1 damage to that land's
//! controller unless they pay {2}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StenchOfEvil.StenchOfEvilEffect", apply)];

/// Destroys each Plains on the battlefield; for each one actually destroyed, deals 1 damage to its controller unless
/// they can pay and do pay {2}.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let cost = ManaCost::parse("{2}").ok()?;
    let plains: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.has_type(id, CardType::Land) && game.has_subtype(id, "Plains")
        })
        .collect();
    for land in plains {
        if game.obj(land).zone != Zone::Battlefield {
            continue;
        }
        let land_ctrl = game.obj(land).controller;
        let zcc = game.obj(land).zcc;
        destroy_with(game, land, true);
        let destroyed = game.obj(land).zone != Zone::Battlefield || game.obj(land).zcc != zcc;
        if destroyed {
            let paid = pay_mana(game, d, land_ctrl, &cost);
            if d.stopped() {
                return None;
            }
            if !paid {
                deal_damage(game, src, Target::Player(land_ctrl), 1, false);
            }
        }
    }
    Some(())
}
