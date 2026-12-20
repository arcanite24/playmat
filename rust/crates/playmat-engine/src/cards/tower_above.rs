//! Tower Above: "Until end of turn, target creature gets +4/+4 and gains trample, wither, and 'When this creature
//! attacks, target creature blocks it this turn if able.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TowerAbove.TowerAboveEffect", apply)];

/// Gives the target creature +4/+4, trample, wither, and the lure-on-attack triggered ability until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    Arc::make_mut(&mut game.boosts).push(Boost {
        target,
        zcc,
        power: 4,
        toughness: 4,
        until_end_of_turn: true,
        until_turn_of: None,
        noncreature_too: false,
        switch: false,
    });
    grant(game, target, &AbilityDef::TrampleAbility);
    grant(game, target, &AbilityDef::WitherAbility);
    let trigger_ability = AbilityDef::TriggeredAbility {
        on: Trigger::Attacks,
        effects: vec![EffectDef::MustBeBlockedByTargetSourceEffect { end_of_combat: false }],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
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
        rule: "Whenever this creature attacks, target creature blocks it this turn if able.".into(),
    };
    grant(game, target, &trigger_ability);
    Some(())
}
