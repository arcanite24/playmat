//! Headliner Scarlett: "When Headliner Scarlett enters, creatures target player controls can't block this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeadlinerScarlett.HeadlinerScarlettEntersEffect", apply)];

/// Adds an end-of-turn restriction preventing creatures the target player controls from blocking.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let filter = Filter(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "you".into() },
    ]);
    game.eot_effects.push((
        EffectDef::CantBlockAllEffect { filter, duration: Duration::EndOfTurn },
        target_player,
        cx.source_id(),
    ));
    Some(())
}
