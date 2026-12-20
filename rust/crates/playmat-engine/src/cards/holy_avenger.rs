//! Holy Avenger: "Whenever equipped creature deals combat damage, you may put an Aura card from your hand onto the
//! battlefield attached to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HolyAvenger.HolyAvengerEffect", apply)];

/// Offers to put an Aura card from the controller's hand onto the battlefield attached to the equipped creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let perm = if game.obj(src).zone == Zone::Battlefield {
        game.attached(src)
    } else {
        game.obj(src).attached_to.map(|(to, _)| to).filter(|&to| game.obj(to).zone == Zone::Battlefield)
    };
    let Some(permanent) = perm else { return Some(()) };
    let hand = game.player(controller).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| {
            let def = game.obj(c).def.clone();
            if !def.has_subtype("Aura") || game.protected_from(permanent, c) {
                return false;
            }
            match def.spell.targets.first() {
                Some(crate::card::TargetDef::TargetPermanent { filter, .. }) => {
                    game.filter_matches(filter, controller, Some(c), permanent)
                }
                _ => false,
            }
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &hand, &possible, 0, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand || game.obj(permanent).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(permanent).zcc;
    game.attach_entering = Some((card, permanent, target_zcc));
    enter_battlefield(game, d, card, controller, false);
    if game.attach_entering.is_some_and(|(a, _, _)| a == card) {
        game.attach_entering = None;
    }
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield && game.attached(card) == Some(permanent) && log::kept(game) {
        let line = format!(
            "{} put {} on the battlefield attached to {}.",
            log::player(controller),
            log::object(game, card),
            log::object(game, permanent)
        );
        log::inform(game, line);
    }
    Some(())
}
