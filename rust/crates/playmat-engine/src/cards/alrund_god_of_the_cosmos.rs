//! Alrund, God of the Cosmos // Hakka, Whispering Raven:
//! - Alrund gets +1/+1 for each card in your hand and each foretold card you own in exile.
//! - At the beginning of your end step, choose a card type, then reveal the top two cards of your library. Put all
//!   cards of the chosen type revealed this way into your hand and the rest on the bottom of your library in any
//!   order.

use super::*;

const CARD_TYPES: &[&str] = &[
    "Artifact",
    "Battle",
    "Creature",
    "Enchantment",
    "Instant",
    "Kindred",
    "Land",
    "Planeswalker",
    "Sorcery",
];

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("AlrundGodOfTheCosmos.BoostSourceEffect", is_source, Layer::ModifyPt(alrund_boost))
        .args(&["text", "text", "text"]),
    Handler::effect("AlrundGodOfTheCosmos.ChooseCardTypeEffect", choose_card_type),
    Handler::effect("AlrundGodOfTheCosmos.AlrundGodOfTheCosmosEffect", alrund_effect),
];

fn is_source(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn alrund_boost(game: &Game, cx: &StaticCx, _: ObjId) -> (i32, i32) {
    let you = cx.controller;
    let hand = game.player(you).hand.len() as i32;
    let foretold = game
        .exile
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.owner == you && o.foretold_turn.is_some()
        })
        .count() as i32;
    let n = hand + foretold;
    (n, n)
}

fn card_type_from_name(name: &str) -> Option<CardType> {
    match name {
        "Artifact" => Some(CardType::Artifact),
        "Battle" => Some(CardType::Battle),
        "Creature" => Some(CardType::Creature),
        "Enchantment" => Some(CardType::Enchantment),
        "Instant" => Some(CardType::Instant),
        "Kindred" => Some(CardType::Kindred),
        "Land" => Some(CardType::Land),
        "Planeswalker" => Some(CardType::Planeswalker),
        "Sorcery" => Some(CardType::Sorcery),
        _ => None,
    }
}

/// `ChooseCardTypeEffect`: prompts the controller to choose one card type and saves it on the source object.
fn choose_card_type(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let choices: Vec<String> = CARD_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if log::kept(game) {
        let line = format!("{}: {} has chosen: {}", log::object(game, id), log::player(you), chosen);
        log::inform(game, line);
    }
    game.obj_mut(id).add_info("chosen type", &format!("Chosen type: {}", chosen));
    game.obj_mut(id).chosen_type = Some(chosen);
    Some(())
}

/// Reveals the top two cards of the controller's library, puts all cards of the chosen type into their hand, and
/// puts the rest on the bottom of their library in any order.
fn alrund_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let chosen_ty = game.obj(cx.source_id()).chosen_type.as_deref().and_then(card_type_from_name);
    let top: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: top.iter().map(|&c| (c, Zone::Library)).collect(),
    });
    let mut to_hand: Vec<ObjId> = Vec::new();
    let mut to_bottom: Vec<ObjId> = Vec::new();
    for c in top {
        let matches = chosen_ty.is_some_and(|ty| game.obj(c).def.types.contains(&ty));
        if matches {
            to_hand.push(c);
        } else {
            to_bottom.push(c);
        }
    }
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    if !put_on_library(game, d, you, &to_bottom, false, true) {
        return None;
    }
    Some(())
}
