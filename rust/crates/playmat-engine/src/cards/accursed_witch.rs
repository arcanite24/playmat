//! Accursed Witch // Infectious Curse:
//! Front: "Spells your opponents cast that target Accursed Witch cost {1} less to cast. When Accursed Witch dies,
//! return it to the battlefield transformed under your control attached to target opponent."
//! Back: "Enchant player. Spells you cast that target enchanted player cost {1} less to cast. At the beginning of
//! enchanted player's upkeep, that player loses 1 life and you gain 1 life."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AccursedWitch.AccursedWitchReturnTransformedEffect", return_transformed),
    Handler::cost(
        "AccursedWitch.InfectiousCurseCostReductionEffect",
        CostKind::Reduce,
        applies_curse_reduction,
        reduce_curse_cost,
    ),
];

/// Returns Accursed Witch from the graveyard transformed into Infectious Curse under your control, attached to the
/// targeted opponent. Checks player protection against the back face before moving it.
fn return_transformed(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(attach_to) = cx.player(0) else { return Some(()) };
    let (card, zcc) = cx.source;
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).zcc != zcc {
        return Some(());
    }
    let Some(back) = game.obj(card).def.transform_back.clone() else { return Some(()) };
    let is_aura = back.has_subtype("Aura");
    let front = std::mem::replace(&mut game.obj_mut(card).def, back.clone());
    if is_aura && (game.player_protected_from(attach_to, card) || back.spell.targets.is_empty()) {
        game.obj_mut(card).def = front;
        return Some(());
    }
    // Temporarily clear `spell.targets` so `enter_battlefield` does not prompt to pick an Aura target;
    // the full back face is restored and attached directly to `attach_to` immediately after entering.
    if is_aura {
        let mut entering_back = (*back).clone();
        entering_back.spell.targets.clear();
        game.obj_mut(card).def = Arc::new(entering_back);
    }
    game.obj_mut(card).front = Some(front);
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        if is_aura {
            game.obj_mut(card).def = back;
            game.attach_to_player(card, attach_to);
        }
    } else if let Some(orig) = game.obj_mut(card).front.take() {
        game.obj_mut(card).def = orig;
    }
    Some(())
}

/// Spells you cast while Infectious Curse is attached to a player.
fn applies_curse_reduction(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.seat == cx.controller && game.obj(cx.source).attached_to_player.is_some()
}

/// Reduce generic cost by {1} if the spell targets the enchanted player (real cast checks chosen targets; playable
/// check inspects possible targets).
fn reduce_curse_cost(game: &Game, cx: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    let Some(enchanted) = game.obj(cx.source).attached_to_player else { return };
    let targets_enchanted =
        if let Some(item) = game.stack.iter().rev().find(|i| i.card == of.card && i.ability.is_none()) {
            item.targets.iter().flatten().any(|t| matches!(t, Target::Player(p) if *p == enchanted))
        } else {
            let spell = &of.face.spell;
            let mut targets: Vec<TargetDef> = Vec::new();
            for k in 0..spell.modes.len().max(1) {
                targets.extend(spell.mode(k).1.iter().cloned());
            }
            targets
                .iter()
                .any(|def| possible_targets(game, of.seat, def, Some(of.card)).0.contains(&enchanted))
        };
    if targets_enchanted {
        cost.generic = cost.generic.saturating_sub(1);
    }
}
