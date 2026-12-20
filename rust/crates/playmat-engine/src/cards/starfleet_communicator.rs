//! Starfleet Communicator: "Equipped creature has \"Whenever this creature attacks, draw X cards, then you may put up
//! to X land cards from your hand onto the battlefield tapped, where X is the number of other creatures you control
//! with a Communicator attached to them.\""

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("StarfleetCommunicator.StarfleetCommunicatorEffect", apply)];

/// Counts creatures controlled by `you` (other than `equipped`) that have a Communicator attached.
fn count_other_communicator_creatures(game: &Game, you: Seat, equipped: ObjId) -> usize {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            id != equipped
                && !o.phased_out
                && o.controller == you
                && game.has_type(id, CardType::Creature)
                && game.attachments(id).any(|att| {
                    game.obj(att).zone == Zone::Battlefield
                        && !game.obj(att).phased_out
                        && game.has_subtype(att, "Communicator")
                })
        })
        .count()
}

/// Draws X cards, then lets the controller put up to X land cards from their hand onto the battlefield tapped,
/// where X is the number of other creatures they control with a Communicator attached.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let o = game.obj(src);
    let equipped = if o.zone == Zone::Battlefield && o.zcc == cx.source.1 {
        o.attached_to.map(|(id, _)| id)
    } else {
        o.lki_attached_to.map(|(id, _)| id)
    };
    let Some(equipped) = equipped else { return Some(()) };
    let count = count_other_communicator_creatures(game, you, equipped);
    if count > 0 {
        draw(game, you, count);
        let hand = game.player(you).hand.clone();
        if !hand.is_empty() {
            let lands: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
            let chosen = choose_cards(game, d, you, &hand, &lands, 0, count, "land cards")?;
            if !chosen.is_empty() && !put_cards(game, d, you, &chosen, PutCards::BattlefieldTapped) {
                return None;
            }
        }
    }
    Some(())
}
