//! Curse of the Cabal: "Target player sacrifices half the permanents they control of their choice, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CurseOfTheCabal.CurseOfTheCabalSacrificeEffect", apply),
    Handler::effect("CurseOfTheCabal.CurseOfTheCabalTriggeredAbilityConditionalDelay", delay),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == target_player && !game.obj(id).phased_out)
        .collect();
    let amount = perms.len() / 2;
    if amount < 1 {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, target_player, &perms, &perms, amount, amount, &rule)?;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }
    Some(())
}

fn delay(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.player(0).unwrap_or_else(|| cx.controller());
    let permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && !game.obj(*id).phased_out)
        .collect();
    if permanents.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &permanents, &permanents, 0, 1, &rule)?;
    if let Some(permanent) = chosen.first().copied() {
        sacrifice(game, permanent);
        add_counters_by(game, cx.source_id(), "time", 2, Some(you));
    }
    Some(())
}
