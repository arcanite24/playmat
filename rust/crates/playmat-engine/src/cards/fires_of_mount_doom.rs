//! Fires of Mount Doom: "{2}{R}: Exile the top card of your library. You may play that card this turn. When you play
//! a card this way, Fires of Mount Doom deals 2 damage to each player."

use super::*;
use crate::card::Amount;
use crate::state::{Delayed, ResolvedStatic};

const PLAY_HANDLER: &str = "FiresOfMountDoom.PlayTopExiled";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FiresOfMountDoom.FiresOfMountDoomEffect", apply),
    Handler::as_though("FiresOfMountDoom.PlayTopExiled", AsThough::PlayThen(can_play, on_play)),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    let handler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(card), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    if cx.target_obj(game, 0) != Some(id) {
        return None;
    }
    Some(PlayWay::default())
}

fn on_play(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    let idx = game.card_statics.iter().position(|r| {
        r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_HANDLER)
            && r.targets.first().is_some_and(|(t, _)| *t == Target::Obj(spell))
    });
    let Some(idx) = idx else {
        return Some(());
    };
    game.card_statics.remove(idx);
    let delayed = Delayed {
        rule: "When you play a card this way, {this} deals 2 damage to each player".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DamagePlayersEffect { amount: Amount::Fixed(2), controller: "any".into() }],
        source_zcc: game.obj(source).zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(source, controller) });
    Some(())
}
