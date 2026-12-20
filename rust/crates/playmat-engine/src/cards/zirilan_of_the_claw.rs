//! Zirilan of the Claw:
//! "{1}{R}{R}, {T}: Search your library for a Dragon permanent card, put that card onto the battlefield, then shuffle.
//! That Dragon gains haste until end of turn. Exile it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZirilanOfTheClaw.ZirilanOfTheClawEffect", apply)];

/// Searches the controller's library for a Dragon permanent card, puts it onto the battlefield, shuffles, grants it
/// haste until end of turn, and schedules a delayed trigger to exile it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let can_search = !cards::cant_search_library(game, controller, controller, src);
    let filter = crate::card::Filter(vec![
        crate::card::Pred::PermanentCard,
        crate::card::Pred::Subtype { s: "Dragon".into() },
    ]);
    let chosen = search_library(game, d, controller, &filter, 0, 1, src)?;
    if let Some(&card) = chosen.first() {
        put_onto_battlefield(game, d, card, controller);
        if game.obj(card).zone == Zone::Battlefield {
            grant(game, card, &AbilityDef::HasteAbility);
            let name = game.obj(card).name().to_string();
            let zcc = game.obj(card).zcc;
            let delayed = Delayed {
                rule: format!("At the beginning of the next end step, exile {name}."),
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
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, controller) });
        }
    }
    if can_search {
        let mut library = std::mem::take(&mut game.player_mut(controller).library);
        game.rng.shuffle(&mut library);
        game.player_mut(controller).library = library;
    }
    Some(())
}
