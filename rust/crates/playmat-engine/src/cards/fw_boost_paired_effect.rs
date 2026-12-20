//! BoostPairedEffect: "As long as {this} is paired with another creature, each of those creatures gets +P/+T."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("BoostPairedEffect", affects, Layer::ModifyPt(boost)).args(&["int", "int"]),
];

/// Returns the soulbond partner if the source and partner are mutually paired creatures on the battlefield under the
/// same controller.
fn paired_partner(game: &Game, source: ObjId) -> Option<ObjId> {
    let s = game.obj(source);
    if s.zone != Zone::Battlefield {
        return None;
    }
    let (other, oz) = s.paired_with?;
    let po = game.obj(other);
    if po.zone == Zone::Battlefield
        && po.zcc == oz
        && po.controller == s.controller
        && po.paired_with == Some((source, s.zcc))
        && game.has_type(source, CardType::Creature)
        && game.has_type(other, CardType::Creature)
    {
        Some(other)
    } else {
        None
    }
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(partner) = paired_partner(game, cx.source) else {
        return false;
    };
    id == cx.source || id == partner
}

fn boost(_game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let p = cx.arg_int(0).unwrap_or(0);
    let t = cx.arg_int(1).unwrap_or(0);
    (p, t)
}
