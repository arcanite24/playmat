//! Starlight Spectacular: "Parade! - At the beginning of combat on your turn, choose creatures you control one at a
//! time until each creature you control has been chosen. Each of those creatures gets +1/+1 until end of turn for each
//! creature chosen before it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StarlightSpectacular.StarlightSpectacularEffect", apply)];

/// Has the controller choose all creatures they control in order, then gives each +N/+N until end of turn where N is
/// the number of creatures chosen before it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let all: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    let count = all.len();
    if count < 1 {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &all, &all, count, count, "the first creature you choose gets +0/+0")?;
    for (idx, id) in chosen.into_iter().enumerate() {
        let b = idx as i32;
        if b > 0 && game.obj(id).zone == Zone::Battlefield {
            boost(game, id, b, b, Duration::EndOfTurn);
        }
    }
    Some(())
}
