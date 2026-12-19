//! Jocasta, Automaton Avenger: "Whenever you attack with your commander, if this card is in your graveyard, you may
//! return it to the battlefield tapped and attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JocastaAutomatonAvenger.JocastaAutomatonAvengerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Graveyard {
        return Some(());
    }
    let you = cx.controller();
    if !put_cards(game, d, you, &[src], crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let in_combat = matches!(
        game.step,
        Some(Step::DeclareAttackers | Step::DeclareBlockers | Step::FirstCombatDamage | Step::CombatDamage)
    );
    if in_combat && game.obj(src).zone == Zone::Battlefield {
        let defender = game.opponent(you);
        let pw = choose_defender(game, d, you, defender)?;
        let o = game.obj_mut(src);
        o.attacking = Some(defender);
        o.attacking_pw = pw;
        join_combat(game, src);
    }
    Some(())
}
