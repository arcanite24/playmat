//! Odds // Ends (Odds): "Flip a coin. If it comes up heads, counter target instant or sorcery spell. If it comes up
//! tails, copy that spell and you may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("OddsEnds.OddsEffect", apply).effects(&["new CopyTargetStackObjectEffect()"])];

/// Non-winnable coin flip (`PlayerImpl.flipCoin(source, game, false)`): true for heads, false for tails.
fn flip_unwinnable(game: &mut Game, seat: Seat, source: ObjId) -> bool {
    let mut heads = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(heads),
            combat: false,
            source: Some(source),
            ..cards::Event::new(cards::EventType::FlipCoins, seat)
        };
        if !cards::replace_event(game, &mut ev, 0) {
            heads = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let line = format!("{} flipped {}{}", log::player(seat), if heads { "Heads" } else { "Tails" }, from);
        log::inform(game, line);
    }
    heads
}

/// Flips a coin; on heads counters the targeted spell, on tails copies it with optional new targets.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let heads = flip_unwinnable(game, you, cx.source_id());
    if heads {
        if log::kept(game) {
            log::inform(game, "Odds: Spell countered".to_string());
        }
        if let Some(spell) = cx.obj(0) {
            if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
                note_countered(game, spell, cx.source_id(), you);
                Arc::make_mut(&mut game.stack)
                    .retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
                game.move_to(spell, Zone::Graveyard);
            }
        }
    } else {
        if log::kept(game) {
            log::inform(game, "Odds: Spell will be copied".to_string());
        }
        if let Some(copy_eff) = cx.effects.first() {
            cx.run(game, d, std::slice::from_ref(copy_eff));
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
