//! Breath of Fury: "Enchant creature you control. When enchanted creature deals combat damage to a player,
//! sacrifice it and attach Breath of Fury to a creature you control. If you do, untap all creatures you control and
//! after this phase, there is an additional combat phase."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "BreathOfFury.BreathOfFuryAbility",
        "new DealsDamageToAPlayerAttachedTriggeredAbility(new BreathOfFuryEffect(), \"enchanted creature\", false, false, true)",
        always,
    ),
    Handler::effect("BreathOfFury.BreathOfFuryEffect", apply),
];

fn always(_game: &Game, _item: &StackItem) -> bool {
    true
}

/// Sacrifices the enchanted creature, attaches Breath of Fury to another creature you control, untaps all creatures
/// you control, and adds an extra combat phase after this phase.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let aura = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(attached) = game.attached(aura) else {
        return Some(());
    };
    if game.obj(attached).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc_before = game.obj(attached).zcc;
    sacrifice(game, attached);
    if game.obj(attached).zone == Zone::Battlefield && game.obj(attached).zcc == zcc_before {
        return Some(());
    }
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != attached && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "creature to attach to")?;
    let Some(&new_host) = chosen.first() else {
        return Some(());
    };
    if game.obj(new_host).zone != Zone::Battlefield || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let new_zcc = game.obj(new_host).zcc;
    game.attach_to(aura, new_host, new_zcc);
    let to_untap: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    for c in to_untap {
        untap(game.obj_mut(c));
    }
    game.extra_phases.push((you, Step::BeginCombat, None, false));
    Some(())
}
