//! Archfiend of Spite: "Flying.
//! Whenever a source an opponent controls deals damage to Archfiend of Spite, that source's controller loses that
//! much life unless they sacrifice that many permanents.
//! Madness {3}{B}{B}"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ArchfiendOfSpite.ArchfiendOfSpiteAbility",
        "new SourceDealsDamageToThisTriggeredAbility(new ArchfiendOfSpiteEffect())",
        from_opponent,
    ),
    Handler::effect("ArchfiendOfSpite.ArchfiendOfSpiteEffect", apply),
];

fn from_opponent(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    item.targets
        .first()
        .and_then(|g| g.first())
        .is_some_and(|t| matches!(t, Target::Player(p) if *p != item.controller))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    if game.player(player).lost {
        return Some(());
    }
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == player)
        .collect();
    let count = amount as usize;
    let lose_life = if perms.len() < count {
        true
    } else {
        let msg = format!("Lose {amount} life instead of sacrificing {amount} permanents?");
        choose_use(game, d, player, &msg)?
    };
    if lose_life {
        lose_life_by(game, player, amount, Some(cx.source_id()), false);
    } else {
        let chosen = choose_cards(game, d, player, &perms, &perms, count, count, "to sacrifice")?;
        for perm in chosen {
            if game.obj(perm).zone == Zone::Battlefield {
                sacrifice(game, perm);
            }
        }
    }
    Some(())
}
