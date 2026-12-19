//! Circu, Dimir Lobotomist: "Whenever you cast a blue spell, exile the top card of target player's library.
//! Whenever you cast a black spell, exile the top card of target player's library. Your opponents can't cast
//! nonland cards with the same name as a card exiled with Circu, Dimir Lobotomist."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CircuDimirLobotomist.CircuDimirLobotomistEffect", apply),
    Handler::rule(
        "CircuDimirLobotomist.CircuDimirLobotomistRuleModifyingEffect",
        Rule::CantCast(cant_cast),
    ),
];

/// Exiles the top card of the target player's library linked to this permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let Some(&card) = game.player(target_player).library.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
    }
    Some(())
}

/// Prevents opponents from casting spells with the same name as any card exiled with this permanent.
fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> bool {
    if !cx.opponent(seat) {
        return false;
    }
    let zone = (cx.source, game.obj(cx.source).zcc);
    let spell_name = game.obj(id).name();
    game.exile.iter().copied().any(|c| {
        if game.obj(c).exiled_with != Some(zone) {
            return false;
        }
        let exiled_name = game.obj(c).name();
        exiled_name == spell_name || exiled_name == face.name.as_str()
    })
}
