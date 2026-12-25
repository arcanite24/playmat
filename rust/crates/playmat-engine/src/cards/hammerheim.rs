//! Hammerheim: "{T}: Target creature loses all landwalk abilities until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Hammerheim.HammerheimEffect", apply)];

fn is_landwalk(ab: &AbilityDef) -> bool {
    matches!(
        ab,
        AbilityDef::IslandwalkAbility
            | AbilityDef::PlainswalkAbility
            | AbilityDef::SwampwalkAbility
            | AbilityDef::MountainwalkAbility
            | AbilityDef::ForestwalkAbility
            | AbilityDef::LandwalkAbility { .. }
    )
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let turn = game.turn;
    let mut lose: Vec<AbilityDef> =
        game.obj(target).def.abilities.iter().filter(|a| is_landwalk(a)).cloned().collect();
    for a in game.granted_abilities(target) {
        if is_landwalk(&a) && !lose.contains(&a) {
            lose.push(a);
        }
    }
    if !lose.is_empty() {
        game.lost_until_eot.retain(|(_, _, _, t)| *t == turn);
        for ab in lose {
            game.lost_until_eot.push((target, zcc, ab, turn));
        }
    }
    Some(())
}
