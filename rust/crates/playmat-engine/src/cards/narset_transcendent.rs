//! Narset Transcendent:
//! - "+1: Look at the top card of your library. If it's a noncreature, nonland card, you may reveal it and put it into
//!   your hand."
//! - "-2: When you cast your next instant or sorcery spell from your hand this turn, it gains rebound."
//! - "-9: You get an emblem with 'Your opponents can't cast noncreature spells.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NarsetTranscendent.NarsetTranscendentEffect1", look_top_may_reveal_to_hand),
    Handler::trigger(
        "NarsetTranscendent.NarsetTranscendentTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new NarsetTranscendentGainReboundEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        cast_from_hand,
    ),
    Handler::effect("NarsetTranscendent.NarsetTranscendentGainReboundEffect", gain_rebound),
    Handler::rule("NarsetTranscendentEmblem.NarsetTranscendentCantCastEffect", Rule::CantCast(emblem_cant_cast)),
];

/// +1: Look at the top card of your library; if it is a noncreature, nonland card, you may reveal it and put it into
/// your hand.
fn look_top_may_reveal_to_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let zcc = game.obj(src).zcc;
    game.looked_at.push(crate::state::LookedAt { viewer: you, source: src, zcc, bare: false, cards: vec![card] });
    if !game.has_type(card, CardType::Creature) && !game.has_type(card, CardType::Land) {
        let name = game.obj(card).def.name.clone();
        if choose_use(game, d, you, &format!("Reveal {name} and put it into your hand?"))? {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc,
                paren: false,
                cards: vec![(card, Zone::Library)],
            });
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}

/// Delayed trigger check: only matches instant or sorcery spells cast from your hand.
fn cast_from_hand(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.obj(spell).cast_from == Some(Zone::Hand)
}

/// Grants rebound to the spell on the stack so it is exiled on resolution and castable on its owner's next upkeep.
fn gain_rebound(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let def = Arc::make_mut(&mut game.obj_mut(spell).def);
    if !def.abilities.iter().any(|a| matches!(a, AbilityDef::ReboundAbility)) {
        def.abilities.push(AbilityDef::ReboundAbility);
    }
    Some(())
}

/// Emblem rule: opponents cannot cast noncreature spells.
fn emblem_cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    cx.opponent(seat) && !face.is(CardType::Creature)
}
