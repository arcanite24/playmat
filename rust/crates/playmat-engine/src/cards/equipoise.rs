//! Equipoise: "At the beginning of your upkeep, for each land target player controls in excess of the number you
//! control, choose a land they control, then the chosen permanents phase out. Repeat this process for artifacts and
//! creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Equipoise.EquipoiseEffect", apply)];

/// Phases out excess lands, then excess artifacts, then excess creatures controlled by target player compared to the
/// controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    if target == you || game.player(target).lost {
        return Some(());
    }
    for (card_type, singular, plural) in [
        (CardType::Land, "land", "lands"),
        (CardType::Artifact, "artifact", "artifacts"),
        (CardType::Creature, "creature", "creatures"),
    ] {
        let yours = game
            .battlefield
            .iter()
            .filter(|&&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, card_type))
            .count();
        let theirs: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == target && game.has_type(o, card_type))
            .collect();
        if theirs.len() <= yours {
            continue;
        }
        let excess = theirs.len() - yours;
        let noun = if excess > 1 { plural } else { singular };
        let rule = format!("{noun} of target player");
        let chosen = choose_cards(game, d, you, &theirs, &theirs, excess, excess, &rule)?;
        for o in chosen {
            phase_out(game, o);
        }
    }
    Some(())
}
