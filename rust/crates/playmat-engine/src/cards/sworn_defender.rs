//! Sworn Defender: "{1}: Sworn Defender's power becomes the toughness of target creature blocking or being blocked
//! by Sworn Defender minus 1 until end of turn, and Sworn Defender's toughness becomes 1 plus the power of that
//! creature until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SwornDefender.SwornDefenderEffect", apply)];

/// Sets the source's base power to the target creature's toughness minus 1 and its base toughness to the target
/// creature's power plus 1 until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let (tp, tt) = if game.obj(target).zone == Zone::Battlefield {
        game.power_toughness(target)
    } else if let (Some(lp), Some(lt)) = (cx.item.lki_power, cx.item.lki_toughness) {
        (lp, lt)
    } else {
        game.power_toughness(target)
    };
    if cx.source_on_battlefield(game) {
        let new_power = tt.saturating_sub(1);
        let new_toughness = tp.saturating_add(1);
        let at = game.timestamp();
        let (src, zcc) = cx.source;
        game.base_pt_until_eot.push((src, zcc, new_power, new_toughness, at));
    }
    Some(())
}
