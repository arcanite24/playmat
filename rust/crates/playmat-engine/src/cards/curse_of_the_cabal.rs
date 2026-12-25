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
    let Some(active) = game.active else {
        return Some(());
    };
    let permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == active && !game.obj(*id).phased_out && !cant_be_sacrificed(game, *id))
        .collect();
    if permanents.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, active, "Sacrifice a permanent to delay Curse of the Cabal?")? {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, active, &permanents, &permanents, 1, 1, &rule)?;
    if let Some(permanent) = chosen.first().copied() {
        if game.obj(permanent).zone == Zone::Battlefield {
            sacrifice(game, permanent);
            add_counters_by(game, cx.source_id(), "time", 2, Some(active));
        }
    }
    Some(())
}
