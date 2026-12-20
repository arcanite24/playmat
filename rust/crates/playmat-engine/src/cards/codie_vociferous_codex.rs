//! Codie, Vociferous Codex: "You can't cast permanent spells. {4}, {T}: Add {W}{U}{B}{R}{G}. When you cast your next
//! spell this turn, exile cards from the top of your library until you exile an instant or sorcery card with lesser
//! mana value. Until end of turn, you may cast that card without paying its mana cost. Put each other card exiled this
//! way on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("CodieVociferousCodex.CodieVociferousCodexCantCastEffect", Rule::CantCast(cant_cast)),
    Handler::trigger(
        "CodieVociferousCodex.CodieVociferousCodexDelayedTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new CodieVociferousCodexEffect(), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        any_spell,
    ),
    Handler::effect("CodieVociferousCodex.CodieVociferousCodexEffect", exile_and_cast),
];

/// `CAST_SPELL`: you can't cast permanent spells.
fn cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    seat == cx.controller && face.is_permanent_card()
}

/// The delayed trigger fires on the next spell you cast this turn; the base trigger checks controller and event.
fn any_spell(_: &Game, _: &StackItem) -> bool {
    true
}

/// Exiles cards from the top of your library until an instant or sorcery card with mana value less than the cast
/// spell's (`cx.item.x`, set to the cast spell's mana value including X by `SpellCast` triggering). If found, exiles
/// it and allows you to cast it without paying its mana cost until end of turn, then puts the remaining cards on the
/// bottom of your library in a random order. If none is found, exiles all of them and puts them on the bottom in a
/// random order.
fn exile_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let spell_mv = cx.item.x;
    let mut to_exile = Vec::new();
    let mut to_cast = None;
    for c in game.player(you).library.clone() {
        to_exile.push(c);
        let obj = game.obj(c);
        if (obj.is(CardType::Instant) || obj.is(CardType::Sorcery)) && (obj.def.mana_value() as i32) < spell_mv {
            to_cast = Some(c);
            break;
        }
    }
    if let Some(card) = to_cast {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let turn = game.turn;
            let o = game.obj_mut(card);
            o.may_play = Some((you, turn));
            o.play_free = true;
            o.cast_only = true;
        }
        to_exile.retain(|c| *c != card);
    } else {
        for &c in &to_exile {
            game.move_to(c, Zone::Exile);
        }
    }
    if !to_exile.is_empty() && !put_cards(game, d, you, &to_exile, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
