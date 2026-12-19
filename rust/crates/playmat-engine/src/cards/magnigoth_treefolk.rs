//! Magnigoth Treefolk: "Domain: For each basic land type among lands you control, Magnigoth Treefolk has landwalk of
//! that type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "MagnigothTreefolk.MagnigothTreefolkEffect",
    is_source,
    Layer::Ability(landwalk_abilities),
)];

/// Applies only to Magnigoth Treefolk while it is on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
        && game.obj(id).zone == Zone::Battlefield
        && !game.abilities_lost_at(id).is_some_and(|at| cx.timestamp < at)
}

/// Grants landwalk for each basic land type present among lands controlled by the source's controller.
fn landwalk_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let table: [(&str, AbilityDef); 5] = [
        ("Plains", AbilityDef::PlainswalkAbility),
        ("Island", AbilityDef::IslandwalkAbility),
        ("Swamp", AbilityDef::SwampwalkAbility),
        ("Mountain", AbilityDef::MountainwalkAbility),
        ("Forest", AbilityDef::ForestwalkAbility),
    ];
    let mut out = Vec::new();
    for (subtype, ability) in table {
        let has_land = game.battlefield.iter().any(|&o| {
            let p = game.obj(o);
            p.zone == Zone::Battlefield
                && p.controller == cx.controller
                && game.has_type(o, CardType::Land)
                && game.has_subtype(o, subtype)
        });
        if has_land {
            out.push(ability);
        }
    }
    out
}
