//! Fettergeist: "At the beginning of your upkeep, sacrifice Fettergeist unless you pay {1} for each other creature
//! you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Fettergeist.FettergeistUnlessPaysEffect", apply)];

/// Offers to pay {1} for each other creature the controller controls; sacrifices Fettergeist if declined or unpaid.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let controller = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| p != src && game.obj(p).controller == controller && game.has_type(p, CardType::Creature))
        .count() as u32;
    let message = format!("Pay {{{count}}}?  Or {} will be sacrificed.", game.obj(src).def.name);
    if choose_use(game, d, controller, &message)? {
        let cost = ManaCost { generic: count, ..ManaCost::default() };
        if pay_mana(game, d, controller, &cost) {
            return Some(());
        }
    }
    sacrifice(game, src);
    Some(())
}
