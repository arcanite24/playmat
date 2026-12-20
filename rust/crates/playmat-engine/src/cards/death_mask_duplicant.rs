//! Death-Mask Duplicant: "Imprint - {1}: Exile target creature card from your graveyard. As long as a card exiled
//! with Death-Mask Duplicant has flying, Death-Mask Duplicant has flying. The same is true for fear, first strike,
//! double strike, haste, landwalk, protection, and trample."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "DeathMaskDuplicant.DeathMaskDuplicantEffect",
    is_source,
    Layer::Ability(exiled_keywords),
)];

/// Matches Death-Mask Duplicant while it remains on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

/// Grants the listed keywords, landwalk, and protection abilities found on creature cards exiled with this permanent.
fn exiled_keywords(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let zcc = game.obj(cx.source).zcc;
    let mut out: Vec<AbilityDef> = Vec::new();
    for &(s, sz, card) in &game.exiled_for_source {
        if s != cx.source || sz != zcc {
            continue;
        }
        let o = game.obj(card);
        if o.zone != Zone::Exile || !game.has_type(card, CardType::Creature) {
            continue;
        }
        for a in &o.def.abilities {
            let keep = matches!(
                a,
                AbilityDef::FlyingAbility
                    | AbilityDef::FearAbility
                    | AbilityDef::FirstStrikeAbility
                    | AbilityDef::DoubleStrikeAbility
                    | AbilityDef::HasteAbility
                    | AbilityDef::TrampleAbility
                    | AbilityDef::LandwalkAbility { .. }
                    | AbilityDef::ProtectionAbility { .. }
                    | AbilityDef::ProtectionFromColorAbility { .. }
            );
            if keep && !out.contains(a) {
                out.push(a.clone());
            }
        }
    }
    out
}
