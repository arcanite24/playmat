//! Excavator: "{T}, Sacrifice a basic land: Target creature gains landwalk of each of the land types of the sacrificed
//! land until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Excavator.ExcavatorEffect",
    targeted_creature,
    Layer::Ability(landwalk_abilities),
)
.on_start(capture_sacrificed)];

/// Keeps the target creature at index 0 and appends each land sacrificed to pay the ability's cost.
fn capture_sacrificed(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut out = Vec::new();
    let Some((Target::Obj(target), zcc)) = cx.targets.first().copied() else {
        return Some(out);
    };
    out.push((Target::Obj(target), zcc));
    if let Some(item) = game.resolving_item.as_ref() {
        for &sac in &item.sacrificed {
            out.push((Target::Obj(sac), game.obj(sac).zcc));
        }
    }
    Some(out)
}

/// Applies to the targeted creature while it remains the same permanent on the battlefield.
fn targeted_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Grants each basic landwalk matching the subtypes of the sacrificed land(s).
fn landwalk_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    let mapping = [
        ("Forest", AbilityDef::ForestwalkAbility),
        ("Plains", AbilityDef::PlainswalkAbility),
        ("Island", AbilityDef::IslandwalkAbility),
        ("Mountain", AbilityDef::MountainwalkAbility),
        ("Swamp", AbilityDef::SwampwalkAbility),
    ];
    for (t, _) in cx.targets.iter().skip(1) {
        let Target::Obj(sac) = t else { continue };
        let subtypes = &game.obj(*sac).def.subtypes;
        for (name, ability) in &mapping {
            if subtypes.iter().any(|s| s == *name) && !out.contains(ability) {
                out.push(ability.clone());
            }
        }
    }
    out
}
