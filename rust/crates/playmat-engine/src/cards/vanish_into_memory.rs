//! Vanish into Memory: "Exile target creature. You draw cards equal to that creature's power. At the beginning of your
//! next upkeep, return that card to the battlefield under its owner's control. If you do, discard cards equal to that
//! creature's toughness."

use super::*;

const RETURN_HANDLER: &str = "VanishIntoMemory.VanishIntoMemoryReturnFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VanishIntoMemory.VanishIntoMemoryEffect", apply),
    Handler::effect(RETURN_HANDLER, return_from_exile),
];

/// Exiles the targeted creature, draws cards equal to its power, and schedules returning it at the beginning of the
/// controller's next upkeep (if it is not a token).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(target).0;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone != Zone::Exile {
        return Some(());
    }
    if power > 0 {
        draw(game, you, power as usize);
    }
    if !game.obj(target).token {
        let zcc = game.obj(target).zcc;
        let effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_HANDLER})).ok()?;
        let delayed = Delayed {
            rule: "At the beginning of your next upkeep, return that card to the battlefield under its owner's control."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect],
            source_zcc: cx.source.1,
            fixed: vec![(target, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_first_upkeep.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            ..StackItem::spell(cx.source_id(), you)
        });
    }
    Some(())
}

/// Returns the exiled card to the battlefield under its owner's control, then has the ability's controller discard
/// cards equal to its toughness.
fn return_from_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for card in cx.objs(0) {
        if game.obj(card).zone != Zone::Exile || game.obj(card).token {
            continue;
        }
        let owner = game.obj(card).owner;
        enter_battlefield(game, d, card, owner, false);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            let toughness = game.power_toughness(card).1;
            if toughness > 0 {
                discard(game, d, you, toughness);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
