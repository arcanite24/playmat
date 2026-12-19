//! Cosima, God of the Voyage // The Omenkeel:
//! Front: "At the beginning of your upkeep, you may exile Cosima. If you do, it gains 'Whenever a land you control
//! enters, if Cosima is exiled, you may put a voyage counter on it. If you don't, return Cosima to the battlefield with
//! X +1/+1 counters on it and draw X cards, where X is the number of voyage counters on it.'"
//! Back: "Whenever a Vehicle you control deals combat damage to a player, that player exiles that many cards from the
//! top of their library. You may play lands from among those cards for as long as they remain exiled."

use super::*;
use crate::card::{Filter, Pred};

const RETURN_EFFECT: &str = "CosimaGodOfTheVoyage.CosimaGodOfTheVoyageReturnEffect";
const EXILE_TRIGGER: &str = "CosimaGodOfTheVoyage.CosimaGodOfTheVoyageTriggeredAbility";
const PLAY_LANDS_STATIC: &str = "CosimaGodOfTheVoyage.TheOmenkeelPlayFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CosimaGodOfTheVoyage.CosimaGodOfTheVoyageEffect", exile_cosima),
    Handler::effect("CosimaGodOfTheVoyage.CosimaGodOfTheVoyageReturnEffect", return_cosima),
    Handler::trigger(
        "CosimaGodOfTheVoyage.CosimaGodOfTheVoyageTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new CosimaGodOfTheVoyageReturnEffect(), StaticFilters.FILTER_PERMANENT)",
        land_entered_while_exiled,
    ),
    Handler::effect("CosimaGodOfTheVoyage.TheOmenkeelEffect", omenkeel_exile),
    Handler::as_though("CosimaGodOfTheVoyage.TheOmenkeelPlayFromExileEffect", AsThough::Play(play_omenkeel_land))
        .lasting(),
];

/// Exiles Cosima from the battlefield. If it moved to exile, installs a repeating delayed trigger watching for lands
/// you control entering while Cosima remains that exiled card object.
fn exile_cosima(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let _you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    game.move_to(src, Zone::Exile);
    if game.obj(src).zone != Zone::Exile {
        return Some(());
    }
    let ret_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_EFFECT})).ok()?;
    let check_handler = serde_json::from_value(serde_json::json!(EXILE_TRIGGER)).ok()?;
    let land_filter = Filter::of(vec![
        Pred::Type { t: CardType::Land },
        Pred::Controller { who: "you".into() },
    ]);
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::EntersAll { filter: land_filter, include_self: false, graveyard: false, batch: false },
        effects: vec![ret_effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: Some(check_handler),
        rule: "Whenever a land you control enters, if {this} is exiled, you may put a voyage counter on it. If you don't, return {this} to the battlefield with X +1/+1 counters on it and draw X cards, where X is the number of voyage counters on it.".into(),
    };
    let delayed = EffectDef::CreateDelayedTriggerEffect {
        ability: Box::new(ability),
        end_of_turn: false,
        until_end_of_next_turn: false,
        until_your_next_turn: false,
        once: false,
        no_copy_targets: false,
    };
    cx.run_on(game, d, &[delayed], vec![Target::Obj(src)]);
    Some(())
}

/// Checks both on trigger and on resolution (intervening "if") that the exiled Cosima object is still in exile with
/// the same zone-change count captured when it was exiled.
fn land_entered_while_exiled(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == h) else { return false };
    let Some(Target::Obj(card)) = dt.targets.first().and_then(|t| t.first()).copied() else {
        return false;
    };
    let Some(exiled_zcc) = dt.target_zcc.first().and_then(|z| z.first()).copied() else {
        return false;
    };
    game.obj(card).zone == Zone::Exile && game.obj(card).zcc == exiled_zcc
}

/// Offers to put a voyage counter on exiled Cosima; otherwise removes the delayed trigger, returns Cosima to the
/// battlefield, draws X cards, and puts X +1/+1 counters on it (where X is its voyage counter count).
fn return_cosima(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(h) = cx.item.from_delayed else { return Some(()) };
    let Some((card, exiled_zcc)) = game.delayed_triggers.iter().find(|dt| dt.holder == h).and_then(|dt| {
        let Target::Obj(card) = dt.targets.first().and_then(|t| t.first()).copied()? else {
            return None;
        };
        let exiled_zcc = dt.target_zcc.first().and_then(|z| z.first()).copied()?;
        Some((card, exiled_zcc))
    }) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Exile || game.obj(card).zcc != exiled_zcc {
        return Some(());
    }
    let current_count = game.obj(card).counter("voyage");
    let msg = format!("Add a voyage counter (current: {current_count})?");
    if choose_use(game, d, you, &msg)? && add_counters_by(game, card, "voyage", 1, Some(you)) > 0 {
        return Some(());
    }
    game.delayed_triggers.retain(|dt| dt.holder != h);
    let new_count = game.obj(card).counter("voyage");
    game.obj_mut(card).counters.retain(|(n, _)| n != "voyage");
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if new_count < 1 {
        return Some(());
    }
    draw(game, you, new_count as usize);
    if game.obj(card).zone == Zone::Battlefield && game.obj(card).zcc == exiled_zcc + 1 {
        add_counters_by(game, card, "+1/+1", new_count, Some(you));
    }
    Some(())
}

/// The damaged player exiles the top X cards of their library, where X is the combat damage dealt. While The Omenkeel
/// remains on the battlefield, its controller may play lands from among those cards for as long as they remain exiled.
fn omenkeel_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let damage = cx.item.x;
    if damage < 1 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(p).library.iter().take(damage as usize).copied().collect();
    let mut exiled_lands = Vec::new();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile && game.has_type(c, CardType::Land) {
            exiled_lands.push(c);
        }
    }
    if exiled_lands.is_empty() || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let static_eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": PLAY_LANDS_STATIC})).ok()?;
    let mut targets = Vec::with_capacity(1 + exiled_lands.len());
    targets.push(Target::Obj(cx.source_id()));
    for c in exiled_lands {
        targets.push(Target::Obj(c));
    }
    cx.run_on(game, d, &[static_eff], targets);
    Some(())
}

/// Allows playing the exiled land cards while The Omenkeel remains the same permanent on the battlefield
/// (`Duration.WhileOnBattlefield`).
fn play_omenkeel_land(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile || !face.is(CardType::Land) {
        return None;
    }
    if cx.target_obj(game, 0) != Some(cx.source) || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if !cx.targets.iter().skip(1).any(|(t, zcc)| *t == Target::Obj(id) && *zcc == o.zcc) {
        return None;
    }
    Some(PlayWay::default())
}
