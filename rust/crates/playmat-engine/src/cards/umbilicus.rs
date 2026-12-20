//! Umbilicus: "At the beginning of each player's upkeep, that player returns a permanent they control to its owner's
//! hand unless they pay 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Umbilicus.BloodClockEffect", apply)];

/// Lets the active player pay 2 life (when above 2 life); otherwise they choose a permanent they control and return it
/// to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(seat) = cx.player(0).or(game.active) else { return Some(()) };
    if game.player(seat).life > 2
        && choose_use(
            game,
            d,
            seat,
            "Pay 2 life? If you don't, return a permanent you control to its owner's hand.",
        )?
    {
        lose_life_by(game, seat, 2, Some(cx.source_id()), false);
        log::inform(
            game,
            format!("{} pays 2 life. They will not return a permanent they control.", log::player(seat)),
        );
        return Some(());
    }
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == seat)
        .collect();
    if perms.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        seat,
        &perms,
        &perms,
        1,
        1,
        "permanent you control to return to its owner's hand",
    )?;
    if let Some(&perm) = chosen.first() {
        if game.obj(perm).zone == Zone::Battlefield {
            let name = game.obj(perm).name().to_string();
            game.move_to(perm, Zone::Hand);
            log::inform(game, format!("{} returns {name} to hand.", log::player(seat)));
        }
    }
    Some(())
}
