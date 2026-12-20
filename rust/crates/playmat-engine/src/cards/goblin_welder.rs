//! Goblin Welder: "{T}: Choose target artifact a player controls and target artifact card in that player's graveyard.
//! If both targets are still legal as this ability resolves, that player simultaneously sacrifices the artifact and
//! returns the artifact card to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GoblinWelder.GoblinWelderEffect", apply),
    Handler::target(
        "GoblinWelder.GoblinWelderTarget",
        "new TargetCardInGraveyard(new FilterArtifactCard())",
        in_that_players_graveyard,
    ),
];

/// Requires the graveyard artifact card to be owned by the first target artifact's controller.
fn in_that_players_graveyard(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Obj(art)) = game.chosen_before.first().copied() else {
        return true;
    };
    if game.obj(art).zone != Zone::Battlefield {
        return true;
    }
    game.obj(id).owner == game.obj(art).controller
}

/// If both targets are still legal, sacrifices the battlefield artifact and puts the graveyard artifact card onto the
/// battlefield under its owner's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (Some(art), Some(card)) = (cx.obj(0), cx.obj(1)) else {
        return Some(());
    };
    if game.obj(art).zone != Zone::Battlefield || game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    if owner != game.obj(art).controller {
        return Some(());
    }
    sacrifice(game, art);
    put_onto_battlefield(game, d, card, owner);
    if d.stopped() {
        return None;
    }
    Some(())
}
