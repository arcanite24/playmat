//! Shay Cormac: "{1}: Permanents your opponents control lose hexproof, indestructible, protection, shroud, and ward
//! until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShayCormac.ShayCormacEffect", apply)];

/// Removes hexproof, indestructible, protection, shroud, and ward from permanents opponents control until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let turn = game.turn;
    let mut lose: Vec<(ObjId, u32, AbilityDef, u32)> = Vec::new();
    for &p in game.battlefield.iter() {
        let obj = game.obj(p);
        if obj.controller == you {
            continue;
        }
        let zcc = obj.zcc;
        let all_abs: Vec<AbilityDef> =
            obj.def.abilities.iter().cloned().chain(game.granted_abilities(p)).collect();
        for ab in all_abs {
            if matches!(
                ab,
                AbilityDef::HexproofAbility
                    | AbilityDef::HexproofFromAbility { .. }
                    | AbilityDef::IndestructibleAbility
                    | AbilityDef::ProtectionAbility { .. }
                    | AbilityDef::ProtectionFromColorAbility { .. }
                    | AbilityDef::ShroudAbility
                    | AbilityDef::WardAbility { .. }
            ) {
                lose.push((p, zcc, ab, turn));
            }
        }
    }
    game.lost_until_eot.retain(|(_, _, _, t)| *t == turn);
    game.lost_until_eot.extend(lose);
    Some(())
}
