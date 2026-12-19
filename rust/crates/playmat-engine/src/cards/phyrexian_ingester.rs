//! Phyrexian Ingester: "Imprint - When Phyrexian Ingester enters the battlefield, you may exile target nontoken
//! creature. Phyrexian Ingester gets +X/+Y, where X is the exiled creature card's power and Y is its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PhyrexianIngester.PhyrexianIngesterImprintEffect", imprint),
    Handler::continuous("PhyrexianIngester.PhyrexianIngesterBoostEffect", is_source, Layer::ModifyPt(imprinted_pt)),
];

/// Exiles the targeted nontoken creature and, if Phyrexian Ingester is still on the battlefield, imprints it.
fn imprint(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let on_bf = cx.source_on_battlefield(game);
    game.move_to(target, Zone::Exile);
    if on_bf && game.obj(target).zone == Zone::Exile {
        game.obj_mut(target).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, target));
        let name = game.obj(target).name().to_string();
        game.obj_mut(src).add_info("imprint", &format!("[Imprinted card - {name}]"));
    }
    Some(())
}

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Sums the power and toughness of all exiled cards imprinted on this permanent.
fn imprinted_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let zcc = game.obj(cx.source).zcc;
    let mut power = 0;
    let mut toughness = 0;
    for &(s, sz, card) in &game.exiled_for_source {
        if s == cx.source && sz == zcc && game.obj(card).zone == Zone::Exile {
            let (p, t) = game.power_toughness(card);
            power += p;
            toughness += t;
        }
    }
    (power, toughness)
}
