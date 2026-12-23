//! Winnow: "Destroy target nonland permanent if another permanent with the same name is on the battlefield.
//! Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Winnow.WinnowEffect", apply)];

fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(target).name().to_string();
    let count = game.battlefield.iter().filter(|&&o| game.obj(o).name() == name).count();
    if count > 1 {
        destroy_with(game, target, true);
    }
    Some(())
}
