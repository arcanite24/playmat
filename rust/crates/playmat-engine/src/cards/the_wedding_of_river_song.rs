//! The Wedding of River Song: "Draw two cards, then you may exile a nonland card from your hand with a number of time
//! counters on it equal to its mana value. Then target opponent does the same. Cards exiled this way that don't have
//! suspend gain suspend. Time travel."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheWeddingOfRiverSong.TheWeddingOfRiverSongEffect", apply)];

/// Marks an exiled card as suspended with `count` time counters and grants suspend's triggered abilities if it lacks
/// them.
fn add_time_counters_and_suspend(game: &mut Game, card: ObjId, count: i32) {
    if game.obj(card).zone != Zone::Exile || game.obj(card).token {
        return;
    }
    let o = game.obj_mut(card);
    if count > 0 {
        o.add_counters("time", count);
    }
    o.suspended = true;
    let has_suspend = o.def.abilities.iter().any(|a| {
        matches!(
            a,
            AbilityDef::SuspendAbility { .. }
                | AbilityDef::TriggeredAbility { on: Trigger::StepBegins { suspended: true, .. }, .. }
                | AbilityDef::TriggeredAbility { on: Trigger::SuspendLastCounter, .. }
        )
    });
    if !has_suspend {
        let old = o.def.clone();
        let mut def = (*old).clone();
        def.abilities.push(AbilityDef::TriggeredAbility {
            on: Trigger::StepBegins {
                step: "upkeep".into(),
                who: "you".into(),
                graveyard: false,
                suspended: true,
                command: false,
            },
            effects: vec![EffectDef::SuspendRemoveTimeCounterEffect],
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
            check: None,
            rule: "At the beginning of your upkeep, if this card is suspended, remove a time counter from it.".into(),
        });
        def.abilities.push(AbilityDef::TriggeredAbility {
            on: Trigger::SuspendLastCounter,
            effects: vec![EffectDef::SuspendPlayCardEffect],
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
            check: None,
            rule: "When the last time counter is removed from {this}, if it's exiled, ".into(),
        });
        if o.printed_def.is_none() {
            o.printed_def = Some(old);
        }
        o.def = Arc::new(def);
    }
}

/// First the controller, then the targeted opponent: draw two cards, then optionally exile a nonland card from hand
/// with time counters equal to its mana value and suspend if it lacks suspend.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let players = [Some(you), cx.player(0)];
    let rule = item_rule(game, cx.item);
    for p in players.into_iter().flatten() {
        if game.player(p).lost {
            continue;
        }
        draw(game, p, 2);
        let nonlands: Vec<ObjId> =
            game.player(p).hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
        if nonlands.is_empty() {
            continue;
        }
        if !choose_use(game, d, p, "Suspend a nonland card from your hand?")? {
            continue;
        }
        let chosen = choose_cards(game, d, p, &nonlands, &nonlands, 1, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Hand {
                let mv = game.obj(card).def.mana_value() as i32;
                game.move_to(card, Zone::Exile);
                add_time_counters_and_suspend(game, card, mv);
            }
        }
    }
    Some(())
}
