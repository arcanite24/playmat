//! Mask of the Schemer: "Whenever equipped creature deals combat damage to a player, it connives X, where X is
//! the amount of damage it dealt to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MaskOfTheSchemer.MaskOfTheSchemerEffect", apply)];

/// Looks up the equipped creature (or LKI) and the most recent combat damage it dealt to a player this turn, then
/// has that creature connive that many times.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let Some((attached, zcc)) =
        (if src.zone == Zone::Battlefield && src.zcc == cx.source.1 { src.attached_to } else { src.lki_attached_to })
    else {
        return Some(());
    };
    let amount = game
        .watch
        .damage
        .iter()
        .rev()
        .find(|seen| {
            seen.source == attached
                && seen.source_zcc == zcc
                && seen.combat
                && matches!(seen.to, Target::Player(_))
                && seen.amount > 0
        })
        .map_or(0, |seen| seen.amount);
    if amount < 1 {
        return Some(());
    }
    let still = game.obj(attached).zone == Zone::Battlefield && game.obj(attached).zcc == zcc;
    let p = game.obj(attached).controller;
    draw(game, p, amount as usize);
    let gone = discard(game, d, p, amount);
    if d.stopped() {
        return None;
    }
    let n = gone.iter().filter(|c| !game.has_type(**c, CardType::Land)).count() as i32;
    if still && n > 0 && game.obj(attached).zone == Zone::Battlefield && game.obj(attached).zcc == zcc {
        put_counters(game, attached, "+1/+1", n, p);
    }
    Some(())
}
