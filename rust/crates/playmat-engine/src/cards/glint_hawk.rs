//! Glint Hawk: "Flying. When Glint Hawk enters, sacrifice it unless you return an artifact you control to its owner's
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GlintHawk.GlintHawkEffect", apply)];

/// Optionally returns an artifact the controller controls to its owner's hand; otherwise sacrifices Glint Hawk.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == you && game.has_type(p, CardType::Artifact))
        .collect();
    if !artifacts.is_empty() && choose_use(game, d, you, "Return an artifact you control to its owner's hand?")? {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &artifacts, &artifacts, 1, 1, &rule)?;
        if let Some(&p) = chosen.first() {
            if game.obj(p).zone == Zone::Battlefield {
                game.move_to(p, Zone::Hand);
                return Some(());
            }
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
