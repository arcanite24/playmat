//! Unruly Krasis: "Trample. Whenever Unruly Krasis attacks, you may have the base power and toughness of another
//! target creature you control become X/X until end of turn, where X is Unruly Krasis's power. {3}{G}{U}: Adapt 3."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnrulyKrasis.UnrulyKrasisEffect", apply)];

/// Sets the target creature's base power and toughness to X/X until end of turn, where X is the source's power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let x = game.power_toughness(cx.source_id()).0;
    let at = game.timestamp();
    let zcc = game.obj(target).zcc;
    game.base_pt_until_eot.push((target, zcc, x, x, at));
    Some(())
}
