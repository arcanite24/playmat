//! Skeletonize: "Skeletonize deals 3 damage to target creature. When a creature dealt damage this way dies this
//! turn, create a 1/1 black Skeleton creature token with '{B}: Regenerate this creature.'"

use super::*;

const CHECK_NAME: &str = "Skeletonize.SkeletonizeDelayedTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Skeletonize.SkeletonizeEffect", apply).tokens(&["SkeletonRegenerateToken"]),
    Handler::trigger(
        CHECK_NAME,
        "new DiesCreatureTriggeredAbility(new CreateTokenEffect(new SkeletonRegenerateToken()), false)",
        check_died,
    ),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let token = cx.tokens[0].clone();
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::DiesAll {
            filter: crate::card::Filter::creatures(),
            include_self: true,
            this_unfiltered: false,
            graveyard: false,
            batch: false,
            only_to_controller_graveyard: false,
        },
        effects: vec![EffectDef::CreateTokenEffect {
            token,
            amount: crate::card::Amount::Fixed(1),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        }],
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
        check: serde_json::from_value::<TriggerHandler>(serde_json::json!(CHECK_NAME)).ok(),
        rule: "When a creature dealt damage this way dies this turn, create a 1/1 black Skeleton creature token with \"{B}: Regenerate this creature\"".into(),
    };
    create_delayed_trigger(game, cx.item, &ability, cx.legal, cx.source, true, false, true);
    Some(())
}

fn check_died(game: &Game, item: &StackItem) -> bool {
    let Some((died, _)) = item.died else { return false };
    let zcc = game.obj(died).zcc;
    game.damaged_by_source
        .iter()
        .any(|(s, o, oz)| *s == item.card && *o == died && (*oz == zcc || *oz + 1 == zcc))
}
