//! Impromptu Raid: "{2}{R/G}: Reveal the top card of your library. If it isn't a creature card, put it into your
//! graveyard. Otherwise, put that card onto the battlefield. That creature gains haste. Sacrifice it at the beginning
//! of the next end step."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("ImpromptuRaid.ImpromptuRaidEffect", apply)];

/// Reveals the top card of the controller's library; noncreatures go to the graveyard, creatures enter the battlefield
/// with haste and are sacrificed at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    if log::kept(game) {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
    }
    if !game.has_type(card, CardType::Creature) {
        game.move_to(card, Zone::Graveyard);
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
        let delayed = Delayed {
            rule: "At the beginning of the next end step, that permanent's controller sacrifices it.".into(),
            sacrifice: vec![(card, zcc)],
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
