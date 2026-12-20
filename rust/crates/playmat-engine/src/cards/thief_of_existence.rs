//! Thief of Existence: "When you cast this spell, exile up to one target noncreature, nonland permanent an opponent
//! controls with mana value 4 or less. If you do, this creature gains 'When this creature leaves the battlefield,
//! target opponent draws a card.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThiefOfExistence.ThiefOfExistenceTargetEffect", apply)];

/// Exiles the targeted permanent; if it moves to exile and Thief of Existence is still on the stack, grants it the
/// leaves-the-battlefield trigger.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone != Zone::Exile {
        return Some(());
    }
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Stack || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    let old = game.obj(src).def.clone();
    let mut def = (*old).clone();
    def.abilities.push(AbilityDef::TriggeredAbility {
        on: Trigger::LeavesBattlefield,
        effects: vec![EffectDef::DrawCardTargetEffect { amount: Amount::Fixed(1), optional: false }],
        targets: vec![TargetDef::TargetOpponent],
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
        rule: "When {this} leaves the battlefield, target opponent draws a card.".into(),
    });
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(old);
    }
    o.def = Arc::new(def);
    Some(())
}
