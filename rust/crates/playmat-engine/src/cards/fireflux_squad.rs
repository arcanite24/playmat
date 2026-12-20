//! Fireflux Squad: "Haste. Whenever Fireflux Squad attacks, you may exile another target attacking creature you
//! control. If you do, reveal cards from the top of your library until you reveal a creature card. Put that card onto
//! the battlefield tapped and attacking and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FirefluxSquad.FirefluxSquadEffect", apply)];

/// Exiles the targeted attacking creature, reveals from top of library until a creature card is revealed, puts that
/// card onto the battlefield tapped and attacking, and puts the rest on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    let lib = game.player(controller).library.clone();
    let mut revealed = Vec::new();
    let mut to_battlefield = None;
    for card in lib {
        revealed.push(card);
        if game.obj(card).def.is(CardType::Creature) {
            to_battlefield = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
        });
    }
    let Some(creature) = to_battlefield else {
        if !put_on_library(game, d, controller, &revealed, false, false) {
            return None;
        }
        return Some(());
    };
    game.obj_mut(creature).tapped = true;
    enter_battlefield(game, d, creature, controller, false);
    if d.stopped() {
        return None;
    }
    if game.obj(creature).zone == Zone::Battlefield {
        revealed.retain(|&c| c != creature);
        if let Some((defender, pw)) = choose_attack_defender(game, d, controller) {
            let o = game.obj_mut(creature);
            o.tapped = true;
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, creature);
        } else if d.stopped() {
            return None;
        }
    }
    if !put_on_library(game, d, controller, &revealed, false, false) {
        return None;
    }
    Some(())
}
