//! Jadzi, Oracle of Arcavios // Journey to the Oracle:
//! Magecraft: Whenever you cast or copy an instant or sorcery spell, reveal the top card of your library. If it's a
//! nonland card, you may cast it by paying {1} rather than paying its mana cost. If it's a land card, put it onto
//! the battlefield.
//! Journey to the Oracle: You may put any number of land cards from your hand onto the battlefield. Then if you
//! control eight or more lands, you may discard a card. If you do, return Journey to the Oracle to its owner's hand.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JadziOracleOfArcavios.JadziOracleOfArcaviosEffect", jadzi),
    Handler::effect("JadziOracleOfArcavios.JourneyToTheOracleEffect", journey),
];

/// Reveals the top card of your library. If it's a land card, puts it onto the battlefield; otherwise offers to cast
/// it by paying {1} rather than paying its mana cost.
fn jadzi(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, game.obj(card).zone)],
    });
    if game.obj(card).is(CardType::Land) {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let message = format!("Cast revealed card {} by paying {{1}}?", game.obj(card).name());
    if !choose_use(game, d, you, &message)? {
        return Some(());
    }
    let full = game.obj(card).def.clone();
    let parts: Vec<(usize, Arc<CardDef>)> =
        castable_parts(&full).into_iter().filter(|(_, p)| !p.is(CardType::Land)).collect();
    if parts.is_empty() {
        return Some(());
    }
    let options = free_cast_choices(&full, &parts);
    let pick = if options.len() == 1 {
        options[0]
    } else {
        match ask(game, d, you, &Query::ChooseAbility { source: card, abilities: options.clone() }) {
            Answer::Ability(o, k) if o == card && options.contains(&k) => k,
            Answer::Stop => return None,
            _ => return Some(()),
        }
    };
    let before = game.clone();
    let o = game.obj_mut(card);
    if !full.room.is_empty() {
        o.adventurer = Some(full.clone());
        o.def = full.room[pick].clone();
        o.room_cast = Some(pick);
    } else if let Some(back) = full.back.clone().filter(|_| pick == 1) {
        o.front = Some(full.clone());
        o.def = back;
    } else if let Some(adventure) = full.adventure.clone().filter(|_| pick == 0) {
        o.adventurer = Some(full.clone());
        o.def = adventure;
    }
    game.cast_permit = Some((
        card,
        PlayWay { mana: Some(crate::card::ManaCost { generic: 1, ..crate::card::ManaCost::default() }), costs: Vec::new() },
    ));
    if !cast(game, d, you, card) {
        *game = before;
    }
    game.cast_permit = None;
    if d.stopped() {
        return None;
    }
    Some(())
}

/// Lets you put any number of land cards from your hand onto the battlefield.
fn journey(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let lands: Vec<ObjId> = hand.iter().copied().filter(|c| game.obj(*c).is(CardType::Land)).collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &hand,
        &lands,
        0,
        lands.len(),
        "put any number of land cards from your hand onto the battlefield",
    )?;
    if chosen.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
