//! Shallow Grave: "Return the top creature card of your graveyard to the battlefield. That creature gains haste until
//! end of turn. Exile it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShallowGrave.ShallowGraveEffect", apply)];

/// Returns the top (last) creature card from your graveyard to the battlefield, grants it haste until end of turn,
/// and sets up a delayed trigger to exile it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let card = game
        .player(you)
        .graveyard
        .iter()
        .rev()
        .copied()
        .find(|&c| game.has_type(c, CardType::Creature));
    let Some(card) = card else { return Some(()) };
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
        let delayed = crate::state::Delayed {
            rule: "At the beginning of the next end step, exile that permanent.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(card, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
