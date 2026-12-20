//! Ogre Battlecaster: "First strike. Whenever Ogre Battlecaster attacks, you may cast target instant or sorcery card
//! from your graveyard by paying {R}{R} in addition to its other costs. If that spell would be put into a graveyard,
//! exile it instead. When you cast that spell, Ogre Battlecaster gets +X/+0 until end of turn, where X is that spell's
//! mana value."

use super::*;
use crate::card::ManaCost;
use crate::state::Boost;

const REFLEXIVE_HANDLER: &str = "OgreBattlecaster.OgreBattlecasterReflexiveEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OgreBattlecaster.OgreBattlecasterEffect", apply),
    Handler::effect(REFLEXIVE_HANDLER, reflexive),
];

/// Offers to cast the targeted instant or sorcery card from your graveyard with {R}{R} added to its mana cost; if cast,
/// queues the reflexive +X/+0 trigger (X = spell's mana value) and marks the card to be exiled instead of going to a
/// graveyard this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let name = game.obj(card).name().to_string();
    if !choose_use(game, d, you, &format!("Cast {name}?"))? {
        return Some(());
    }
    let base_def = game.obj(card).def.clone();
    let original_mv = base_def.mana_value() as i32;
    let rr = ManaCost { colored: [0, 0, 0, 2, 0], text: "{R}{R}".into(), ..Default::default() };
    let total_cost = base_def.cost.plus(&rr);
    game.cast_permit = Some((card, PlayWay { mana: Some(total_cost), costs: Vec::new() }));
    let was_cast = cast_allowed(game, d, you, card);
    game.cast_permit = None;
    if d.stopped() {
        return None;
    }
    if was_cast {
        let spell_mv = game
            .stack
            .iter()
            .find(|i| i.card == card && i.ability.is_none())
            .map(|i| base_def.mana_value() as i32 + i.x.max(0) * base_def.cost.x as i32)
            .unwrap_or(original_mv);
        let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
            "class": "CardEffect",
            "handler": REFLEXIVE_HANDLER,
        })) else {
            return Some(());
        };
        let delayed = Delayed {
            rule: "When you cast that spell, {this} gets +X/+0 until end of turn, where X is that spell's mana value."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect],
            source_zcc: cx.source.1,
            fixed: vec![cx.source],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.pending.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            x: spell_mv,
            ..StackItem::spell(cx.source_id(), you)
        });
        game.exile_if_graveyard.push(card);
    }
    Some(())
}

/// Gives Ogre Battlecaster +X/+0 until end of turn if it is still the same permanent on the battlefield.
fn reflexive(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if cx.source_on_battlefield(game) {
        Arc::make_mut(&mut game.boosts).push(Boost {
            target: cx.source_id(),
            zcc: cx.source.1,
            power: x,
            toughness: 0,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
    }
    Some(())
}
