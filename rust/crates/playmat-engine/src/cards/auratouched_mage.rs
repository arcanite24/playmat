//! Auratouched Mage: "When this creature enters, search your library for an Aura card that could enchant it. If this
//! creature is still on the battlefield, put that Aura card onto the battlefield attached to it. Otherwise, reveal the
//! Aura card and put it into your hand. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AuratouchedMage.AuratouchedMageEffect", apply)];

/// Whether `aura` is an Aura card whose enchant restriction allows it to enchant `target`.
fn aura_can_enchant(game: &Game, aura: ObjId, you: Seat, target: ObjId) -> bool {
    if !game.has_subtype(aura, "Aura") {
        return false;
    }
    if game.obj(target).zone == Zone::Battlefield && game.protected_from(target, aura) {
        return false;
    }
    let Some(tdef) = game.obj(aura).def.spell.targets.first() else {
        return false;
    };
    match tdef {
        TargetDef::TargetPermanent { filter, .. } | TargetDef::TargetPermanentOrPlayer { filter, .. } => {
            game.filter_matches(filter, you, Some(aura), target)
        }
        _ => false,
    }
}

/// Searches the controller's library for an Aura that can enchant the source, attaches it if the source is still on
/// the battlefield (otherwise reveals and puts it into hand), then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let mut chosen: Option<ObjId> = None;

    if !cant_search_library(game, controller, controller, src) {
        let mut shown = game.player(controller).library.clone();
        if let Some(n) = search_limit(game, controller, controller) {
            shown.truncate(n);
        }
        let possible: Vec<ObjId> =
            shown.iter().copied().filter(|&c| aura_can_enchant(game, c, controller, src)).collect();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));

        let mut picked: Vec<ObjId> = Vec::new();
        loop {
            let left: Vec<ObjId> = possible.iter().copied().filter(|c| !picked.contains(c)).collect();
            if let Some((_, so_far)) = &mut game.searching {
                so_far.clone_from(&picked);
            }
            match ask(game, d, controller, &Query::Cards { objs: left.clone(), required: false }) {
                Answer::Obj(o) if picked.contains(&o) => picked.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => {
                    picked.push(o);
                    break;
                }
                Answer::Stop => {
                    game.searching = None;
                    return None;
                }
                Answer::Bool(_) => break,
                _ => {}
            }
            if d.stopped() {
                game.searching = None;
                return None;
            }
        }
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != controller);
        game.pending.extend(fired);
        game.searching = None;
        chosen = picked.first().copied();
    }

    if let Some(aura) = chosen {
        if cx.source_on_battlefield(game) {
            game.attach_entering = Some((aura, src, cx.source.1));
            enter_battlefield(game, d, aura, controller, false);
            if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
                game.attach_entering = None;
            }
            if d.stopped() {
                return None;
            }
        } else {
            if log::kept(game) {
                log::inform(game, format!("{} reveals {}", log::player(controller), log::object(game, aura)));
            }
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: cx.source.1,
                paren: false,
                cards: vec![(aura, Zone::Library)],
            });
            game.move_to(aura, Zone::Hand);
        }
    }

    let mut library = game.player(controller).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(controller).library = library;
    Some(())
}
