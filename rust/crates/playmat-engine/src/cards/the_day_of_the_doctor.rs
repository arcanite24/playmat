//! The Day of the Doctor:
//! - I, II, III: "Exile cards from the top of your library until you exile a legendary card. You may play that card
//!   for as long as this Saga remains on the battlefield. Put the rest of those exiled cards on the bottom of your
//!   library in a random order."
//! - IV: "Choose up to three Doctors. You may exile all other creatures. If you do, this Saga deals 13 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheDayOfTheDoctor.TheDayOfTheDoctorExileEffect", apply_exile),
    Handler::effect("TheDayOfTheDoctor.TheDayOfTheDoctorChooseEffect", apply_choose),
];

/// Exiles cards from the top of your library until a legendary card is exiled, makes that card playable while this
/// Saga remains on the battlefield, and puts the rest on the bottom of your library in a random order.
fn apply_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    let mut rest = Vec::new();
    let mut legendary = None;
    for card in library {
        game.move_to(card, Zone::Exile);
        if game.has_supertype(card, "LEGENDARY") {
            legendary = Some(card);
            break;
        }
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            rest.push(card);
        }
    }
    if let Some(card) = legendary {
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = Some(cx.source);
        }
    }
    if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}

/// Chooses up to three Doctors, then optionally exiles all other creatures and deals 13 damage to you.
fn apply_choose(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let doctors: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_subtype(id, "Doctor"))
        .collect();
    let chosen = choose_cards(game, d, you, &doctors, &doctors, 0, 3, "")?;
    if !choose_use(game, d, you, "Exile all other creatures?")? {
        return Some(());
    }
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && !chosen.contains(&id))
        .collect();
    for id in to_exile {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    deal_damage(game, cx.source_id(), Target::Player(you), 13, false);
    Some(())
}
