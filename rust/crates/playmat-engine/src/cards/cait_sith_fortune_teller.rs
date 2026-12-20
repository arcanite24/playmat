//! Cait Sith, Fortune Teller: "Lucky Slots - At the beginning of combat on your turn, scry 1, then exile the top
//! card of your library. You may play that card this turn. When you exile a card this way, target creature you control
//! gets +X/+0 until end of turn, where X is that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CaitSithFortuneTeller.CaitSithFortuneTellerEffect", apply)];

/// Scries 1, exiles the top card of the controller's library making it playable this turn, and fires the reflexive
/// trigger boosting target creature the controller controls by +X/+0 where X is that card's mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if !scry(game, d, controller, 1, "Scry 1") {
        return None;
    }
    let Some(&card) = game.player(controller).library.first() else {
        return Some(());
    };
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((controller, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = false;
        o.cast_only = false;
    }
    let filter = crate::card::Filter(vec![
        crate::card::Pred::Type { t: crate::card::CardType::Creature },
        crate::card::Pred::Controller { who: "you".into() },
    ]);
    let delayed = crate::state::Delayed {
        rule: format!("target creature you control gets +{mv}/+0 until end of turn."),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![crate::card::EffectDef::BoostTargetEffect {
            power: crate::card::Amount::Fixed(mv),
            toughness: crate::card::Amount::Fixed(0),
            duration: crate::card::Duration::EndOfTurn,
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![crate::card::TargetDef::TargetPermanent {
            filter,
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem {
        delayed: Some(std::sync::Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), controller)
    });
    Some(())
}
