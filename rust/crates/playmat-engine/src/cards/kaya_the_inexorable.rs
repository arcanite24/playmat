//! Kaya the Inexorable: "+1: Put a ghostform counter on up to one target nontoken creature. It gains 'When this
//! creature dies or is put into exile, return it to its owner's hand and create a 1/1 white Spirit creature token
//! with flying.'" and emblem: "At the beginning of your upkeep, you may cast a legendary spell from your hand, from
//! your graveyard, or from among cards you own in exile without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "KayaTheInexorable.KayaTheInexorableTriggeredAbility",
        "new LeavesBattlefieldTriggeredAbility(new KayaTheInexorableEffect(), false)",
        died_or_exiled,
    ),
    Handler::effect("KayaTheInexorable.KayaTheInexorableEffect", return_and_create_spirit)
        .tokens(&["SpiritWhiteToken"]),
    Handler::effect("KayaTheInexorableEmblem.KayaTheInexorableEmblemEffect", emblem_cast_legendary),
];

/// Triggers only when the permanent leaves the battlefield to a graveyard or exile.
/// Matches Java's `KayaTheInexorableTriggeredAbility.checkEventType` (no intervening-if recheck on resolve).
fn died_or_exiled(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == item.card)
        .is_some_and(|l| matches!(l.to, Zone::Graveyard | Zone::Exile))
}

/// Returns the card to its owner's hand if it is still the object that died or was exiled, then creates a 1/1 white
/// Spirit creature token with flying.
fn return_and_create_spirit(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (card, zcc) = cx.source;
    let o = game.obj(card);
    if matches!(o.zone, Zone::Graveyard | Zone::Exile) && o.zcc == zcc + 1 {
        game.move_to(card, Zone::Hand);
    }
    if let Some(tok) = cx.tokens.first() {
        cx.create_tokens(game, d, tok, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Emblem upkeep effect: choose Hand, Graveyard, or Exile, then optionally cast a legendary nonland card from that
/// zone (owned by you, for exile) without paying its mana cost.
fn emblem_cast_legendary(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices = vec!["Hand".to_string(), "Graveyard".to_string(), "Exile".to_string()];
    let q = Query::Choice {
        message: "Cast a legendary spell from hand, graveyard, or exile".into(),
        choices: choices.clone(),
    };
    let zone = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let candidates: Vec<ObjId> = match zone.as_str() {
        "Hand" => game.player(you).hand.clone(),
        "Graveyard" => game.player(you).graveyard.clone(),
        "Exile" => game
            .exile
            .iter()
            .copied()
            .filter(|&c| game.obj(c).zone == Zone::Exile && game.obj(c).owner == you)
            .collect(),
        _ => Vec::new(),
    };
    let options: Vec<ObjId> = candidates
        .into_iter()
        .filter(|&c| {
            !game.has_type(c, CardType::Land)
                && game.obj(c).def.supertypes.iter().any(|s| s == "LEGENDARY")
        })
        .collect();
    let card = match options.len() {
        0 => return Some(()),
        1 => options[0],
        _ => {
            let rule = item_rule(game, cx.item);
            match choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first() {
                Some(&c) => c,
                None => return Some(()),
            }
        }
    };
    super::breaching_dragonstorm::cast_for_free(game, d, you, card, |_, _| true)?;
    Some(())
}
