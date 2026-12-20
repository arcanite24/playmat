//! Invader Parasite: "Imprint: When Invader Parasite enters the battlefield, exile target land. Whenever a land with
//! the same name as the exiled card enters the battlefield under an opponent's control, Invader Parasite deals 2
//! damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("InvaderParasite.InvaderParasiteImprintEffect", imprint),
    Handler::trigger(
        "InvaderParasite.InvaderParasiteTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(2), StaticFilters.FILTER_OPPONENTS_PERMANENT_LAND, false, SetTargetPointer.PLAYER)",
        matches_imprinted,
    ),
];

/// Exiles the targeted land and imprints it on Invader Parasite.
fn imprint(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(land).zone != Zone::Battlefield {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(land, Zone::Exile);
    if game.obj(land).zone == Zone::Exile {
        game.obj_mut(land).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, land));
        let name = game.obj(land).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

/// Checks whether the entering land shares a name with the first card imprinted on this Invader Parasite.
fn matches_imprinted(game: &Game, item: &StackItem) -> bool {
    let Some(entering) = item.entering else { return false };
    let src = item.card;
    let Some((_, src_zcc)) = item.ability else { return false };
    let Some(&(_, _, imprinted)) = game.exiled_for_source.iter().find(|&&(s, z, _)| s == src && z == src_zcc) else {
        return false;
    };
    let entering_obj = game.obj(entering);
    if entering_obj.face_down {
        return false;
    }
    let imprinted_name = game.obj(imprinted).name();
    !imprinted_name.is_empty() && entering_obj.name() == imprinted_name
}
