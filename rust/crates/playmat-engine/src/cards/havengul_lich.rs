//! Havengul Lich: "{1}: You may cast target creature card in a graveyard this turn. When you cast that card this
//! turn, Havengul Lich gains all activated abilities of that card until end of turn."

use super::*;
use crate::state::{DelayedTrigger, Grant};

const DELAYED: &str = "HavengulLich.HavengulLichDelayedTriggeredAbility";
const GAIN_EFFECT: &str = "HavengulLich.HavengulLichGainEffect";
const MARK_PREFIX: &str = "lich_target:";

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("HavengulLich.HavengulLichPlayEffect", AsThough::Play(play_target)),
    Handler::effect("HavengulLich.HavengulLichPlayedEffect", schedule_delayed),
    Handler::effect("HavengulLich.HavengulLichGainEffect", gain_abilities),
    Handler::trigger(
        "HavengulLich.HavengulLichDelayedTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new HavengulLichGainEffect(), StaticFilters.FILTER_SPELL_A, false)",
        is_target_spell,
    ),
];

fn play_target(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || cx.target_obj(game, 0) != Some(id) || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    if face.is(CardType::Land) {
        return None;
    }
    Some(PlayWay::default())
}

fn schedule_delayed(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let zcc = game.obj(target).zcc;
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let gain_eff: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": GAIN_EFFECT,
    }))
    .ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::SpellCast {
            filter: Filter::default(),
            who: "you".into(),
            from_exile: false,
        },
        effects: vec![gain_eff],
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
        check: Some(check),
        rule: "When you cast that card this turn, {this} gains all activated abilities of that card until end of turn."
            .into(),
    };
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    {
        let o = game.obj_mut(holder);
        o.trigger_order = (1 << 32) + holder.0 as u64;
        o.marks.push(format!("{MARK_PREFIX}{}:{}", target.0, zcc));
    }
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: Vec::new(),
        target_zcc: Vec::new(),
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

fn holder_target(game: &Game, holder: ObjId) -> Option<(ObjId, u32)> {
    game.obj(holder).marks.iter().find_map(|m| {
        let rest = m.strip_prefix(MARK_PREFIX)?;
        let (id_s, zcc_s) = rest.split_once(':')?;
        Some((ObjId(id_s.parse().ok()?), zcc_s.parse().ok()?))
    })
}

fn is_target_spell(game: &Game, item: &StackItem) -> bool {
    let Some(holder) = item.from_delayed else {
        return false;
    };
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some((target, _zcc)) = holder_target(game, holder) else {
        return false;
    };
    item.cast_spell == Some(target)
}

fn gain_abilities(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(holder) = cx.item.from_delayed else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((target, _)) = holder_target(game, holder) else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    let abilities: Vec<AbilityDef> = game
        .obj(target)
        .def
        .abilities
        .iter()
        .filter(|a| {
            let elsewhere = matches!(
                a,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
            );
            !elsewhere && (a.activated().is_some() || a.mana().is_some())
        })
        .cloned()
        .collect();
    let grants = Arc::make_mut(&mut game.grants);
    for ability in abilities {
        grants.push(Grant {
            target: src,
            zcc: src_zcc,
            ability,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
