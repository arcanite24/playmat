//! Pitiless Carnage: "Sacrifice any number of permanents you control, then draw that many cards. Plot {1}{B}{B}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PitilessCarnage.PitilessCarnageEffect", apply)];

/// `TargetSacrifice(0, MAX, permanents you control)` chosen with `Player.choose`, each sacrificed in the order
/// chosen, then a card drawn for each permanent sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = game.battlefield.iter().copied().filter(|p| game.obj(*p).controller == you).collect();
    let chosen = choose_cards(game, d, you, &can, &can, 0, usize::MAX, "sacrifice")?;
    let mut sacrificed = 0;
    for p in chosen {
        if game.obj(p).zone == Zone::Battlefield && game.obj(p).controller == you {
            sacrifice(game, p);
            sacrificed += 1;
        }
    }
    if sacrificed > 0 {
        draw(game, you, sacrificed);
    }
    Some(())
}
