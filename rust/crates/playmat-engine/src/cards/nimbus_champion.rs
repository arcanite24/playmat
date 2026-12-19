//! Nimbus Champion: "Flying. Whenever Nimbus Champion attacks, you may return target creature to its owner's hand
//! if that creature's power is less than or equal to the number of Warriors your team controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NimbusChampion.NimbusChampionEffect", apply)];

/// Returns the targeted creature to its owner's hand if its power is at most the number of Warriors you control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let warriors = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && !game.obj(o).phased_out && game.has_subtype(o, "Warrior"))
        .count() as i32;
    if game.power_toughness(creature).0 <= warriors {
        game.move_to(creature, Zone::Hand);
    }
    Some(())
}
