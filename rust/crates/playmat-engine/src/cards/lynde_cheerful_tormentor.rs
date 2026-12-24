//! Lynde, Cheerful Tormentor: "Deathtouch. Whenever a Curse is put into your graveyard from the battlefield, return
//! it to the battlefield attached to you at the beginning of the next end step. At the beginning of your upkeep, you
//! may attach a Curse attached to you to one of your opponents. If you do, draw two cards."

use super::*;
use crate::card::TargetDef;
use crate::state::Delayed;

const RETURN_CURSE: &str = "LyndeCheerfulTormentor.LyndeReturnCurseAtEndStep";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "LyndeCheerfulTormentor.LyndeCheerfulTormentorCurseDiesTriggeredAbility",
        "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new LyndeReturnCurseDelayedEffect(), false, new FilterPermanent(SubType.CURSE, \"a Curse\"), true, true)",
        curse_owned_by_you_died,
    ),
    Handler::effect("LyndeCheerfulTormentor.LyndeReturnCurseDelayedEffect", schedule_return),
    Handler::effect(RETURN_CURSE, return_curse_attached_to_you),
    Handler::effect("LyndeCheerfulTormentor.LyndeCheerfulTormentorAttachCurseEffect", attach_curse_to_opponent),
];

fn curse_owned_by_you_died(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died, _)) = item.died else {
        return false;
    };
    game.obj(died).owner == item.controller
}

fn schedule_return(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((card, _)) = cx.item.died else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_CURSE})).ok()?;
    let delayed = Delayed {
        rule: "Return it to the battlefield attached to you at the beginning of the next end step.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![eff],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn return_curse_attached_to_you(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let def = game.obj(card).def.clone();
    let can_attach = !game.player_protected_from(you, card)
        && def
            .spell
            .targets
            .iter()
            .any(|t| matches!(t, TargetDef::TargetPlayer { .. } | TargetDef::TargetOpponent));
    if !can_attach {
        return Some(());
    }
    let mut entering = (*def).clone();
    entering.spell.targets.clear();
    game.obj_mut(card).def = Arc::new(entering);
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    game.obj_mut(card).def = def;
    if game.obj(card).zone == Zone::Battlefield {
        game.attach_to_player(card, you);
    }
    Some(())
}

fn attach_curse_to_opponent(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let curses: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&c| game.obj(c).attached_to_player == Some(you) && game.has_subtype(c, "Curse"))
        .collect();
    if curses.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &curses, &curses, 1, 1, "Curse attached to you")?;
    let Some(&curse) = chosen.first() else {
        return Some(());
    };
    if game.obj(curse).zone != Zone::Battlefield {
        return Some(());
    }
    if !target_possible(game, you, &TargetDef::TargetOpponent, Some(cx.source_id())) {
        return Some(());
    }
    let Some(opp_chosen) = choose_target(
        game,
        d,
        you,
        &TargetDef::TargetOpponent,
        Some(cx.source_id()),
        "opponent to attach Curse to",
        false,
    ) else {
        return if d.stopped() { None } else { Some(()) };
    };
    let Some(Target::Player(opp)) = opp_chosen.first().copied() else {
        return Some(());
    };
    if !game.player_protected_from(opp, curse) {
        game.attach_to_player(curse, opp);
        draw(game, you, 2);
    }
    Some(())
}
