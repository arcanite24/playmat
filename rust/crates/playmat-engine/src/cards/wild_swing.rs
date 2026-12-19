//! Wild Swing: "Choose three target nonenchantment permanents. Destroy one of them at random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildSwing.WildSwingEffect", apply)];

/// Randomly picks one of the chosen target permanents and destroys it if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let targets: Vec<ObjId> = cx
        .item
        .targets
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Obj(o) = t { Some(*o) } else { None }).collect())
        .unwrap_or_default();
    if targets.is_empty() {
        return Some(());
    }
    let idx = if targets.len() > 1 { game.rng.next_int_bound(targets.len() as i32) as usize } else { 0 };
    let target = targets[idx];
    if game.obj(target).zone == Zone::Battlefield {
        if log::kept(game) {
            log::inform(
                game,
                format!(
                    "{}: The randomly chosen target to destroy is {}",
                    log::object(game, cx.source_id()),
                    log::object(game, target)
                ),
            );
        }
        destroy(game, target);
    }
    Some(())
}
