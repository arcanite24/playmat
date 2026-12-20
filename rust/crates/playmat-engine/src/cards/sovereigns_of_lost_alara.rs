//! Sovereigns of Lost Alara: "Whenever a creature you control attacks alone, you may search your library for an Aura
//! card that could enchant that creature, put it onto the battlefield attached to that creature, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SovereignsOfLostAlara.SovereignsOfLostAlaraEffect", apply)];

fn aura_can_enchant(game: &Game, you: Seat, aura: ObjId, target: ObjId) -> bool {
    let def = game.obj(aura).def.clone();
    if !def.has_subtype("Aura") {
        return false;
    }
    let Some(t) = def.spell.targets.first() else { return false };
    let filter = match t {
        TargetDef::TargetPermanent { filter, .. } => filter,
        _ => return false,
    };
    game.filter_matches(filter, you, Some(aura), target) && !game.protected_from(target, aura)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(attacking) = cx.obj(0) else { return Some(()) };
    if game.obj(attacking).zone != Zone::Battlefield {
        return Some(());
    }
    if !cards::cant_search_library(game, you, you, src) {
        let mut shown = game.player(you).library.clone();
        if let Some(n) = cards::search_limit(game, you, you) {
            shown.truncate(n);
        }
        let possible: Vec<ObjId> =
            shown.iter().copied().filter(|&c| aura_can_enchant(game, you, c, attacking)).collect();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let chosen = choose_cards(game, d, you, &possible, &possible, 0, 1, "");
        game.searching = None;
        let chosen = chosen?;
        let sources = game.trigger_sources();
        let fired =
            game.triggers(sources, |_, _, seat, t| matches!(t, Trigger::OpponentSearchesLibrary) && seat != you);
        game.pending.extend(fired);
        if let Some(&aura) = chosen.first().filter(|_| game.obj(attacking).zone == Zone::Battlefield) {
            let att_zcc = game.obj(attacking).zcc;
            game.attach_entering = Some((aura, attacking, att_zcc));
            put_onto_battlefield(game, d, aura, you);
            if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
                game.attach_entering = None;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
