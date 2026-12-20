//! Monk Class: "The second spell you cast each turn costs {1} less to cast. {W}{U}: Level 2. When this Class becomes
//! level 2, return up to one target nonland permanent to its owner's hand. {1}{W}{U}: Level 3. At the beginning of your
//! upkeep, exile the top card of your library. For as long as it remains exiled, it has 'You may cast this card from
//! exile as long as you've cast another spell this turn.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("MonkClass.MonkClassCondition", second_spell),
    Handler::effect("MonkClass.MonkClassEffect", exile_top),
];

/// `MonkClassCondition`: you have cast exactly one spell so far this turn (so the next spell you cast is the second).
fn second_spell(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().filter(|s| s.caster == you).count() == 1
}

/// `MonkClassCastEffect`: you have cast at least one spell this turn.
fn cast_another_spell_this_turn(game: &Game, seat: Seat) -> bool {
    game.watch.spells.iter().any(|s| s.caster == seat)
}

/// Exiles the top card of your library; for as long as it remains exiled, you may cast it from exile as long as
/// you've cast another spell this turn (lands cannot be played this way).
fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = Some(cast_another_spell_this_turn);
        o.cast_only = true;
        o.any_mana = false;
    }
    Some(())
}
