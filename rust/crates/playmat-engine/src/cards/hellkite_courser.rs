//! Hellkite Courser: "When Hellkite Courser enters the battlefield, you may put a commander you own from the command
//! zone onto the battlefield. It gains haste. Return it to the command zone at the beginning of the next end step."

use super::*;

const RETURN: &str = "HellkiteCourser.HellkiteCourserReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HellkiteCourser.HellkiteCourserEffect", apply),
    Handler::effect(RETURN, return_to_command),
];

/// Lets you choose a commander you own from the command zone, puts it onto the battlefield with haste, and sets up
/// a delayed trigger to return it to the command zone at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let pool: Vec<ObjId> = game
        .command
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is_commander && game.obj(c).owner == you)
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &pool, &pool, 0, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Command {
        return Some(());
    }
    if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: card,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN})).ok()?;
    let delayed = crate::state::Delayed {
        rule: "At the beginning of the next end step, return it to the command zone.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Returns the tracked permanent to the command zone if it is still on the battlefield.
fn return_to_command(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for c in cx.objs(0) {
        if game.obj(c).zone == Zone::Battlefield {
            game.move_to(c, Zone::Command);
        }
    }
    Some(())
}
