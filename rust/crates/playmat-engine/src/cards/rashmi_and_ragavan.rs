//! Rashmi and Ragavan: "Whenever you cast your first spell during each of your turns, exile the top card of target
//! opponent's library and create a Treasure token. Then you may cast the exiled card without paying its mana cost
//! if it's a spell with mana value less than the number of artifacts you control. If you don't cast it this way,
//! you may cast it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RashmiAndRagavan.RashmiAndRagavanTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new CreateTokenEffect(new TreasureToken()), StaticFilters.FILTER_SPELL_A, false)",
        first_spell_on_your_turn,
    ),
    Handler::effect("RashmiAndRagavan.RashmiAndRagavanEffect", apply),
];

fn first_spell_on_your_turn(game: &Game, item: &StackItem) -> bool {
    game.active == Some(item.controller)
        && game
            .watch
            .spells
            .iter()
            .filter(|s| s.caster == item.controller)
            .count()
            == 1
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(&card) = game.player(opp).library.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let artifacts = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .count() as i32;
    let cast = super::breaching_dragonstorm::cast_for_free(game, d, you, card, |g, c| {
        (g.obj(c).def.mana_value() as i32) < artifacts
    })?;
    if !cast && game.obj(card).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = false;
        o.cast_only = true;
    }
    Some(())
}
