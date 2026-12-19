//! Dead Ringers: "Destroy two target nonblack creatures unless either one is a color the other isn't. They can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeadRingers.DeadRingersEffect", apply)];

fn same_colors(a: &[crate::card::Color], b: &[crate::card::Color]) -> bool {
    a.iter().all(|c| b.contains(c)) && b.iter().all(|c| a.contains(c))
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let permanents: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&o| game.obj(o).zone == Zone::Battlefield)
        .collect();
    if permanents.len() < 2 {
        return Some(());
    }
    let first = permanents[0];
    let second = permanents[1];
    let first_colors = game.colors(first);
    let second_colors = game.colors(second);
    if !same_colors(&first_colors, &second_colors) {
        return Some(());
    }
    destroy_with(game, first, false);
    destroy_with(game, second, false);
    Some(())
}
