//! Akroma, Vision of Ixidor: "At the beginning of each combat, until end of turn, each other creature you control
//! gets +1/+1 if it has flying, +1/+1 if it has first strike, and so on for double strike, deathtouch, haste,
//! hexproof, indestructible, lifelink, menace, protection, reach, trample, vigilance, and partner."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AkromaVisionOfIxidor.AkromaVisionOfIxidorEffect", apply)];

const UNIT_KEYWORDS: &[AbilityDef] = &[
    AbilityDef::FlyingAbility,
    AbilityDef::FirstStrikeAbility,
    AbilityDef::DoubleStrikeAbility,
    AbilityDef::DeathtouchAbility,
    AbilityDef::HasteAbility,
    AbilityDef::IndestructibleAbility,
    AbilityDef::LifelinkAbility,
    AbilityDef::MenaceAbility,
    AbilityDef::ReachAbility,
    AbilityDef::TrampleAbility,
    AbilityDef::VigilanceAbility,
];

/// Returns true if `id` has any partner variant ability.
fn has_any_partner(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.def.abilities.iter().any(|a| matches!(a, AbilityDef::PartnerAbility { .. })) {
        return true;
    }
    game.grants
        .iter()
        .any(|g| g.target == id && g.zcc == o.zcc && matches!(g.ability, AbilityDef::PartnerAbility { .. }))
}

/// Returns true if `id` has hexproof or any hexproof-from variant.
fn has_any_hexproof(game: &Game, id: ObjId) -> bool {
    if game.has_ability(id, &AbilityDef::HexproofAbility) {
        return true;
    }
    let o = game.obj(id);
    if o.def.abilities.iter().any(|a| matches!(a, AbilityDef::HexproofFromAbility { .. })) {
        return true;
    }
    game.grants
        .iter()
        .any(|g| g.target == id && g.zcc == o.zcc && matches!(g.ability, AbilityDef::HexproofFromAbility { .. }))
}

/// Returns true if `id` has any protection ability (printed, granted, or from an active battlefield static).
fn has_any_protection(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    let is_prot = |a: &AbilityDef| {
        matches!(a, AbilityDef::ProtectionAbility { .. } | AbilityDef::ProtectionFromColorAbility { .. })
    };
    if o.def.abilities.iter().any(is_prot) {
        return true;
    }
    if game.grants.iter().any(|g| g.target == id && g.zcc == o.zcc && is_prot(&g.ability)) {
        return true;
    }
    if o.lost_all != 0 {
        return false;
    }
    game.battlefield.iter().any(|&src| {
        let s = game.obj(src);
        let ctrl = s.controller;
        s.def.abilities.iter().any(|a| match a {
            AbilityDef::SimpleStaticAbility { effects, graveyard: false, .. } => effects.iter().any(|e| match e {
                EffectDef::GainAbilityAllEffect { ability, filter, .. } if is_prot(ability) => {
                    game.filter_matches(filter, ctrl, Some(src), id)
                }
                EffectDef::GainAbilityAttachedEffect { ability, .. }
                    if is_prot(ability) && game.attached(src) == Some(id) =>
                {
                    true
                }
                _ => false,
            }),
            _ => false,
        })
    })
}

/// Gives each other creature you control +1/+1 until end of turn for each keyword from Akroma's list that it has.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != src && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    for creature in creatures {
        let mut count = 0i32;
        for kw in UNIT_KEYWORDS {
            if game.has_ability(creature, kw) {
                count += 1;
            }
        }
        if has_any_hexproof(game, creature) {
            count += 1;
        }
        if has_any_protection(game, creature) {
            count += 1;
        }
        if has_any_partner(game, creature) {
            count += 1;
        }
        if count > 0 {
            boost(game, creature, count, count, Duration::EndOfTurn);
        }
    }
    Some(())
}
