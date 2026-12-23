//! Headliner Scarlett: "When Headliner Scarlett enters, creatures target player controls can't block this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HeadlinerScarlett.HeadlinerScarlettEntersEffect", apply),
    Handler::effect("HeadlinerScarlett.HeadlinerScarlettExileEffect", exile_top_and_play),
];

/// Exiles the top card of your library face down; you may look at and play it this turn.
fn exile_top_and_play(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&top) = game.player(you).library.first() else { return Some(()) };
    game.move_to(top, Zone::Exile);
    if game.obj(top).zone == Zone::Exile {
        let turn = game.turn;
        let (src, zcc) = cx.source;
        let o = game.obj_mut(top);
        o.face_down = true;
        o.exiled_face_down = true;
        o.exiled_with = Some((src, zcc));
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
    }
    Some(())
}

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
