//! Jaddi Lifestrider: "When Jaddi Lifestrider enters, you may tap any number of untapped creatures you control. You
//! gain 2 life for each creature tapped this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("JaddiLifestrider.JaddiLifestriderEffect", apply)];

/// Lets the controller choose any number of untapped creatures they control, taps them, and gains 2 life for each
/// creature tapped this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            obj.controller == you && !obj.tapped && game.has_type(o, CardType::Creature)
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, usize::MAX, &rule)?;
    let mut tapped_amount = 0i32;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            tap(game, id);
            tapped_amount += 1;
        }
    }
    if tapped_amount > 0 {
        gain_life(game, you, tapped_amount * 2);
    }
    Some(())
}
