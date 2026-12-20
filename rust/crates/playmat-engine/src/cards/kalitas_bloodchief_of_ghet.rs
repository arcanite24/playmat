//! Kalitas, Bloodchief of Ghet: "{B}{B}{B}, {T}: Destroy target creature. If that creature dies this way, create a
//! black Vampire creature token. Its power is equal to that creature's power and its toughness is equal to that
//! creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("KalitasBloodchiefOfGhet.KalitasDestroyEffect", apply).tokens(&["KalitasVampireToken"])];

/// Destroys the target creature; if it dies this way, creates a black Vampire token with that creature's P/T.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let (power, toughness) = game.power_toughness(target);
    destroy_with(game, target, true);
    let o = game.obj(target);
    if o.zone == Zone::Graveyard && o.zcc == zcc + 1 {
        let p = o.power_lki.unwrap_or(power);
        let t = o.toughness_lki.unwrap_or(toughness);
        let mut token = cx.tokens[0].clone();
        token.power = p;
        token.toughness = t;
        cx.create_tokens(game, d, &token, 1);
    }
    Some(())
}
