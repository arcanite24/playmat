//! Shifty Doppelganger: "{3}{U}, Exile Shifty Doppelganger: You may put a creature card from your hand onto the
//! battlefield. If you do, that creature gains haste until end of turn. At the beginning of the next end step,
//! sacrifice that creature. If you do, return Shifty Doppelganger to the battlefield."

use super::*;

const RETURN_EFFECT: &str = "ShiftyDoppelganger.ShiftyDoppelgangerReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ShiftyDoppelganger.ShiftyDoppelgangerExileEffect", apply),
    Handler::effect(RETURN_EFFECT, return_effect),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Put a creature card from your hand onto the battlefield?")? {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &creatures, 1, 1, "")?;
    let Some(&card) = chosen.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let creature_zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(Grant {
        target: card,
        zcc: creature_zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: true,
        until_turn_of: None,
    });
    let src = cx.source_id();
    let src_obj = game.obj(src);
    let exile_zcc =
        if src_obj.zone == Zone::Exile && !src_obj.token && (src_obj.zcc == cx.source.1 || src_obj.zcc == cx.source.1 + 1) {
            Some(src_obj.zcc)
        } else {
            None
        };
    let args = match exile_zcc {
        Some(z) => vec![z.to_string()],
        None => Vec::new(),
    };
    let ret: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": RETURN_EFFECT,
        "args": args,
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice that creature. If you do, return {this} to the battlefield."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![ret],
        source_zcc: cx.source.1,
        fixed: vec![(card, creature_zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

fn return_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    sacrifice(game, creature);
    if game.obj(creature).zone == Zone::Battlefield {
        return Some(());
    }
    if let Some(exile_zcc) = cx.args.first().and_then(|s| s.parse::<u32>().ok()) {
        let src = cx.source_id();
        let src_obj = game.obj(src);
        if src_obj.zone == Zone::Exile && src_obj.zcc == exile_zcc && !src_obj.token {
            put_onto_battlefield(game, d, src, you);
        }
    }
    Some(())
}
