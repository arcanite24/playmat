//! Pyramids: "{2}: Choose one - Destroy target Aura attached to a land; or the next time target land would be destroyed
//! this turn, remove all damage marked on it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("Pyramids.PyramidsPredicate", attached_to_land),
    Handler::replacement(
        "Pyramids.PyramidsEffect",
        &[EventType::DestroyPermanent],
        destroy_applies,
        destroy_replace,
    ),
];

fn attached_to_land(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some((attached, zcc)) = game.obj(id).attached_to else {
        return false;
    };
    let perm = game.obj(attached);
    perm.zone == Zone::Battlefield && perm.zcc == zcc && game.has_type(attached, CardType::Land)
}

fn destroy_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0 && ev.target.is_some() && ev.target == cx.target_obj(game, 0)
}

fn destroy_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else { return false };
    cx.set_left(game, 0);
    if game.obj(target).zone == Zone::Battlefield {
        game.obj_mut(target).damage = 0;
    }
    true
}
