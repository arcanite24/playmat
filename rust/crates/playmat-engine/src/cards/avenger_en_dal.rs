//! Avenger en-Dal: "{2}{W}, {T}, Discard a card: Exile target attacking creature. Its controller gains life equal to
//! its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AvengerEnDal.AvengerEnDalEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(id) = cx.obj(0) else { return Some(()) };
    let zcc = cx.item.target_zcc.first().and_then(|v| v.first()).copied();
    let o = game.obj(id);
    let info = if o.zone == Zone::Battlefield && zcc.is_none_or(|z| o.zcc == z) {
        Some((o.controller, game.power_toughness(id).1))
    } else {
        let left = game
            .watch
            .left_battlefield
            .iter()
            .rev()
            .find(|l| l.id == id && zcc.is_none_or(|z| l.zcc == z));
        left.map(|l| (l.controller, o.toughness_lki.unwrap_or_else(|| game.power_toughness(id).1)))
    };
    if let Some((ctrl, toughness)) = info {
        if !game.player(ctrl).lost && toughness > 0 {
            gain_life(game, ctrl, toughness);
        }
    }
    Some(())
}
