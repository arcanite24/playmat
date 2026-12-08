//! Selvala, Heart of the Wilds: "Whenever another creature enters, its controller may draw a card if its power is
//! greater than each other creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SelvalaHeartOfTheWilds.SelvalaHeartOfTheWildsEffect", apply)];

/// If the entering creature's power (live or LKI) is strictly greater than every other creature on the battlefield's
/// power, asks its controller to draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((Target::Obj(o), zcc)) = cx
        .item
        .targets
        .first()
        .zip(cx.item.target_zcc.first())
        .and_then(|(ts, zs)| ts.first().copied().zip(zs.first().copied()))
    else {
        return Some(());
    };
    let ob = game.obj(o);
    let live = ob.zone == Zone::Battlefield && ob.zcc == zcc;
    let power = if live {
        game.power_toughness(o).0
    } else if ob.zcc == zcc + 1 {
        let Some(p) = ob.power_lki else { return Some(()) };
        p
    } else {
        return Some(());
    };
    let ctrl = ob.controller;
    let greatest = !game.battlefield.iter().any(|b| {
        (!live || *b != o) && game.has_type(*b, CardType::Creature) && game.power_toughness(*b).0 >= power
    });
    if greatest && choose_use(game, d, ctrl, "Draw a card?")? {
        draw(game, ctrl, 1);
    }
    Some(())
}
