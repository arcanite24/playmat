//! Splintering Wind: "{2}{G}: Splintering Wind deals 1 damage to target creature. Create a 1/1 green Splinter
//! creature token. It has flying and 'Cumulative upkeep {G}.' When it leaves the battlefield, it deals 1 damage to
//! you and each creature you control."

use super::*;
use crate::card::{Amount, Pred};

const DELAYED_CHECK: &str = "SplinteringWind.SplinteringWindDelayedTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SplinteringWind.SplinteringWindCreateTokenEffect", apply)
        .effects(&["new CreateTokenEffect(new SplinterToken())"]),
    Handler::trigger(
        DELAYED_CHECK,
        "new LeavesBattlefieldAllTriggeredAbility(new DamageControllerEffect(1), StaticFilters.FILTER_PERMANENT)",
        token_left,
    ),
];

/// Creates the Splinter token and registers a one-shot delayed trigger that deals 1 damage to you and each creature
/// you control when that token leaves the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.objs.len();
    cx.run_on(game, d, &cx.effects[..1], Vec::new());
    if d.stopped() {
        return None;
    }
    let made: Vec<(ObjId, u32)> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).zcc))
        .collect();
    let check = serde_json::from_value::<TriggerHandler>(serde_json::json!(DELAYED_CHECK)).ok();
    let controlled_creatures = Filter::of(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "you".into() },
    ]);
    for (tok, tok_zcc) in made {
        let ability = AbilityDef::TriggeredAbility {
            on: Trigger::LeavesAll { filter: Filter::default(), to_hand: false },
            effects: vec![
                EffectDef::DamageControllerEffect { amount: Amount::Fixed(1) },
                EffectDef::DamageAllEffect { amount: Amount::Fixed(1), filter: controlled_creatures.clone() },
            ],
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
            check,
            rule: "When it leaves the battlefield, it deals 1 damage to you and each creature you control.".into(),
        };
        let mut def = (*game.obj(cx.source_id()).def).clone();
        def.abilities = vec![ability];
        let holder = game.create_obj(Arc::new(def), cx.controller(), Zone::Command);
        game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
        game.obj_mut(holder).marks.push(format!("splinter_{}_{}", tok.0, tok_zcc));
        game.delayed_triggers.push(crate::state::DelayedTrigger {
            holder,
            source: cx.source,
            targets: Vec::new(),
            target_zcc: Vec::new(),
            end_of_turn: false,
            until_end_of_next_turn: None,
            until_your_next_turn: None,
            once: true,
        });
    }
    Some(())
}

/// Checks whether the permanent that left the battlefield is the Splinter token watched by this delayed trigger.
fn token_left(game: &Game, item: &StackItem) -> bool {
    let Some(holder) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(holder)) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let Some(mark) = game.obj(holder).marks.iter().find_map(|m| m.strip_prefix("splinter_")) else {
        return false;
    };
    let Some((id_str, zcc_str)) = mark.split_once('_') else { return false };
    let (Ok(id), Ok(saved_zcc)) = (id_str.parse::<u32>(), zcc_str.parse::<u32>()) else { return false };
    if left.0 != id {
        return false;
    }
    let cur_zcc = game.obj(left).zcc;
    cur_zcc == saved_zcc || cur_zcc == saved_zcc + 1
}
