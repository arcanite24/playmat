//! Sephiroth, Fallen Hero: "Jenova Cells -- Whenever Sephiroth attacks, you may put a cell counter on target
//! creature. Until end of turn, each modified creature you control has base power and toughness 7/5."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SephirothFallenHero.SephirothFallenHeroEffect", apply)];

/// Asks whether to put a cell counter on the targeted creature and adds it if accepted.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let message = format!("Put a cell counter on {}?", log::object(game, target));
    if choose_use(game, d, you, &message)? {
        add_counters_by(game, target, "cell", 1, Some(you));
    }
    Some(())
}
