//! Shape Stealer: "Whenever Shape Stealer blocks or becomes blocked by a creature, change
//! Shape Stealer's base power and toughness to that creature's power and toughness until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShapeStealer.ShapeStealerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let (p, t) = if game.obj(target).zone == Zone::Battlefield {
        game.power_toughness(target)
    } else if let (Some(lp), Some(lt)) = (cx.item.lki_power, cx.item.lki_toughness) {
        (lp, lt)
    } else {
        game.power_toughness(target)
    };
    if cx.source_on_battlefield(game) {
        let at = game.timestamp();
        let (src, zcc) = cx.source;
        game.base_pt_until_eot.push((src, zcc, p, t, at));
    }
    Some(())
}
