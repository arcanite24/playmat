//! Synthetic Destiny: "Exile all creatures you control. At the beginning of the next end step, reveal cards from the
//! top of your library until you reveal that many creature cards, put all creature cards revealed this way onto the
//! battlefield, then shuffle the rest of the revealed cards into your library."

use super::*;

const DELAYED: &str = "SyntheticDestiny.SyntheticDestinyDelayedEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SyntheticDestiny.SyntheticDestinyEffect", apply),
    Handler::effect(DELAYED, apply_delayed),
];

/// Exiles all creatures you control and sets up the next end step delayed trigger for that many creature cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    let count = creatures.len();
    for id in creatures {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DELAYED, "args": [count.to_string()]}))
            .ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, reveal cards from the top of your library until you reveal that many creature cards, put all creature cards revealed this way onto the battlefield, then shuffle the rest of the revealed cards into your library.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Reveals cards from the top of your library until revealing `number_of_cards` creature cards, puts all creature
/// cards revealed this way onto the battlefield, then shuffles your library.
fn apply_delayed(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let number_of_cards = cx.arg_int(0)?.max(0) as usize;
    let library = game.player(you).library.clone();
    let mut creature_cards = Vec::new();
    for card in library {
        if game.has_type(card, CardType::Creature) {
            creature_cards.push(card);
        }
        if creature_cards.len() >= number_of_cards {
            break;
        }
    }
    for card in creature_cards {
        put_onto_battlefield(game, d, card, you);
    }
    let mut remaining = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut remaining);
    game.player_mut(you).library = remaining;
    Some(())
}
