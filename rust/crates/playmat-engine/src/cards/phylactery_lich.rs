//! Phylactery Lich: "As Phylactery Lich enters the battlefield, put a phylactery counter on an artifact you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhylacteryLich.PhylacteryLichEffect", apply)];

/// Lets the controller choose an artifact they control as this enters and puts a phylactery counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Artifact))
        .collect();
    if artifacts.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 1, 1, "artifact you control")?;
    if let Some(&perm) = chosen.first() {
        if game.obj(perm).zone == Zone::Battlefield {
            add_counters_by(game, perm, "phylactery", 1, Some(you));
        }
    }
    Some(())
}
