//! Crush Underfoot: "Choose a Giant creature you control. It deals damage equal to its power to target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrushUnderfoot.CrushUnderfootEffect", apply)];

/// Chooses a Giant creature you control (not targeted) and deals damage equal to its power from this spell to the
/// target creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let giants: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| {
            game.obj(*p).controller == you && game.has_type(*p, CardType::Creature) && game.has_subtype(*p, "Giant")
        })
        .collect();
    if giants.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &giants, &giants, 1, 1, "Giant creature you control")?;
    let Some(&giant) = chosen.first() else { return Some(()) };
    if game.obj(giant).zone != Zone::Battlefield {
        return Some(());
    }
    if log::kept(game) {
        log::inform(game, format!("Crush Underfoot: Chosen Giant is {}", game.obj(giant).name()));
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield {
        let power = game.power_toughness(giant).0;
        deal_damage(game, cx.source_id(), Target::Obj(target), power, false);
    }
    Some(())
}
