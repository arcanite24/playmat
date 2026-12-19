//! Tsabo's Assassin: "{T}: Destroy target creature if it shares a color with the most common color among all
//! permanents or a color tied for most common. A creature destroyed this way can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TsabosAssassin.TsabosAssasinEffect", apply)];

/// Counts each color across active permanents and destroys the target creature without regeneration if it shares a
/// color with the most common color (or one tied for most common).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mut counts = [0usize; 5];
    for &perm in game.battlefield.iter() {
        if game.obj(perm).phased_out {
            continue;
        }
        for c in game.colors(perm) {
            counts[c.index()] += 1;
        }
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    if most == 0 {
        return Some(());
    }
    if game.colors(target).into_iter().any(|c| counts[c.index()] == most) {
        destroy_with(game, target, false);
    }
    Some(())
}
