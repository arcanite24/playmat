//! Grothama, All-Devouring: "Other creatures have 'Whenever this creature attacks, you may have it fight Grothama,
//! All-Devouring.' When Grothama leaves the battlefield, each player draws cards equal to the amount of damage dealt
//! to Grothama this turn by sources they controlled."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "GrothamaAllDevouring.GrothamaAllDevouringGainAbilityEffect",
        other_creature,
        Layer::Ability(attack_fight_ability),
    ),
    Handler::effect("GrothamaAllDevouring.GrothamaAllDevouringFightEffect", fight_grothama),
    Handler::effect("GrothamaAllDevouring.GrothamaAllDevouringDrawCardsEffect", draw_for_damage),
];

fn other_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id != cx.source
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
}

fn attack_fight_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Ok(eff) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": "GrothamaAllDevouring.GrothamaAllDevouringFightEffect",
    })) else {
        return Vec::new();
    };
    let ab = AbilityDef::TriggeredAbility {
        on: Trigger::Attacks,
        effects: vec![eff],
        targets: Vec::new(),
        optional: true,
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
        rule: "Whenever this creature attacks, you may have it fight Grothama, All-Devouring.".into(),
    };
    vec![ab]
}

fn find_grothama(game: &Game) -> Option<ObjId> {
    game.battlefield.iter().copied().find(|&id| {
        game.has_type(id, CardType::Creature)
            && (game.obj(id).def.name == "Grothama, All-Devouring"
                || game.obj(id).def.abilities.iter().any(|a| {
                    matches!(a, AbilityDef::SimpleStaticAbility { effects, .. }
                        if effects.iter().any(|e| matches!(e, EffectDef::CardStatic { handler, .. }
                            if handler.java() == "GrothamaAllDevouring.GrothamaAllDevouringGainAbilityEffect")))
                }))
    })
}

fn fight_grothama(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let attacker = cx.source_id();
    if !cx.source_on_battlefield(game) || !game.has_type(attacker, CardType::Creature) {
        return Some(());
    }
    let Some(grothama) = find_grothama(game) else {
        return Some(());
    };
    if attacker == grothama {
        return Some(());
    }
    let pa = game.power_toughness(attacker).0;
    let pg = game.power_toughness(grothama).0;
    deal_damage(game, grothama, Target::Obj(attacker), pg, false);
    deal_damage(game, attacker, Target::Obj(grothama), pa, false);
    fire_fight_triggers(game, attacker, grothama);
    Some(())
}

fn draw_for_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (id, zcc_after) = cx.source;
    let bf_zcc = zcc_after.saturating_sub(1);
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let total: i32 = game
            .watch
            .damage
            .iter()
            .filter(|d| d.to == Target::Obj(id) && d.to_zcc == bf_zcc && d.source_controller == p && d.amount > 0)
            .map(|d| d.amount)
            .sum();
        if total > 0 {
            draw(game, p, total as usize);
        }
    }
    Some(())
}
