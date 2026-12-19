//! Yawgmoth Demon: "At the beginning of your upkeep, you may sacrifice an artifact. If you don't, tap Yawgmoth Demon and it deals 2 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YawgmothDemon.YawgmothDemonEffect", apply)];

/// Lets the controller sacrifice an artifact; otherwise taps the source if still on the battlefield and deals 2 damage to the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let artifacts: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            game.obj(*id).controller == controller
                && !game.obj(*id).phased_out
                && game.has_type(*id, CardType::Artifact)
        })
        .collect();
    let mut artifact_sacrificed = false;
    if !artifacts.is_empty() && choose_use(game, d, controller, "Sacrifice an artifact?")? {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, controller, &artifacts, &artifacts, 1, 1, &rule)?;
        for id in chosen {
            if game.obj(id).zone == Zone::Battlefield && !game.obj(id).phased_out {
                sacrifice(game, id);
                artifact_sacrificed = true;
            }
        }
    }
    if !artifact_sacrificed && cx.source_on_battlefield(game) {
        let src = cx.source_id();
        tap(game, src);
        deal_damage(game, src, Target::Player(controller), 2, false);
    }
    Some(())
}
