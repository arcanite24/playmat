//! Exclusion Ritual: "Imprint - When Exclusion Ritual enters the battlefield, exile target nonland permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ExclusionRitual.ExclusionRitualImprintEffect", apply),
    Handler::rule(
        "ExclusionRitual.ExclusionRitualReplacementEffect",
        Rule::CantCast(cant_cast_imprinted),
    ),
];

/// True when the spell being cast shares a name with the card imprinted on Exclusion Ritual.
fn cant_cast_imprinted(game: &Game, cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let zcc = game.obj(cx.source).zcc;
    game.exiled_for_source
        .iter()
        .any(|&(s, z, card)| s == cx.source && z == zcc && game.obj(card).zone == Zone::Exile && game.obj(card).name() == face.name)
}

/// Exiles the targeted nonland permanent and imprints it on Exclusion Ritual.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        game.obj_mut(target).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, target));
        let name = game.obj(target).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}
