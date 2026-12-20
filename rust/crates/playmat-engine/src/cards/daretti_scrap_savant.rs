//! Daretti, Scrap Savant: "-2: Sacrifice an artifact. If you do, return target artifact card from your graveyard to
//! the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DarettiScrapSavant.DarettiSacrificeEffect", apply)];

/// Has the controller sacrifice an artifact; if they do, returns the targeted artifact card from their graveyard to
/// the battlefield under their control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Artifact)
        })
        .collect();
    if artifacts.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 1, 1, &rule)?;
    let Some(&artifact) = chosen.first() else { return Some(()) };
    sacrifice(game, artifact);
    if game.obj(artifact).zone == Zone::Battlefield {
        return Some(());
    }
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone == Zone::Graveyard {
        put_onto_battlefield(game, d, card, you);
    }
    Some(())
}
