//! Mordor on the March: "Exile a creature card from your graveyard. Create a token that's a copy of it. It gains haste
//! until end of turn. Exile it at the beginning of the next end step. Storm"

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("MordorOnTheMarch.MordorOnTheMarchEffect", apply)];

/// Exiles a creature card from the controller's graveyard (not targeted), creates a token copy of it, grants the token
/// haste until the controller's next turn (matching XMage's Duration.UntilYourNextTurn), and schedules a delayed
/// trigger to exile it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    let creatures: Vec<ObjId> = gy.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &gy, &creatures, 1, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let before_zcc = game.obj(card).zcc;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile || game.obj(card).zcc != before_zcc + 1 {
        return Some(());
    }
    let made = token_copy_with(game, d, card, you, None, false);
    if d.stopped() {
        return None;
    }
    for &t in &made {
        if game.obj(t).zone == Zone::Battlefield {
            let zcc = game.obj(t).zcc;
            Arc::make_mut(&mut game.grants).push(Grant {
                target: t,
                zcc,
                ability: AbilityDef::HasteAbility,
                until_end_of_turn: false,
                until_turn_of: Some(you),
            });
        }
    }
    let fixed: Vec<(ObjId, u32)> = made.into_iter().map(|t| (t, game.obj(t).zcc)).collect();
    let delayed = Delayed {
        rule: "At the beginning of the next end step, exile that permanent.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
