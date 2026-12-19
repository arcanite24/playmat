//! Weed Strangle: "Destroy target creature. Clash with an opponent. If you win, you gain life equal to that
//! creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WeedStrangle.WeedStrangleEffect", apply)];

/// Destroys the targeted creature, clashes with an opponent, and gains life equal to the creature's last-known
/// toughness if the controller wins the clash.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let toughness = game.power_toughness(creature).1;
    destroy(game, creature);
    let (won, _) = do_clash(game, d, you, cx.source)?;
    if won {
        gain_life(game, you, toughness);
    }
    Some(())
}
