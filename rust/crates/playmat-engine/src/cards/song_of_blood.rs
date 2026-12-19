//! Song of Blood: "Mill four cards. Whenever a creature attacks this turn, it gets +1/+0 until end of turn for each
//! creature card put into your graveyard this way."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("SongOfBlood.SongOfBloodEffect", apply)];

/// Mills four cards, counts how many creature cards ended up in your graveyard this way, and installs an
/// end-of-turn delayed trigger boosting each attacking creature by that amount until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    }
    for &c in &top {
        game.move_to(c, Zone::Graveyard);
    }
    let creatures = top
        .iter()
        .filter(|&&c| game.obj(c).zone == Zone::Graveyard && game.has_type(c, CardType::Creature))
        .count() as i32;
    let rule = format!("Whenever a creature attacks this turn, it gets +{creatures}/0 until end of turn.");
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::AttacksAll {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            attacker_controller: false,
        },
        effects: vec![EffectDef::BoostTargetEffect {
            power: Amount::Fixed(creatures),
            toughness: Amount::Fixed(0),
            duration: Duration::EndOfTurn,
        }],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: true,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule,
    };
    let mut def = (*game.obj(cx.source_id()).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(crate::state::DelayedTrigger {
        holder,
        source: cx.source,
        targets: Vec::new(),
        target_zcc: Vec::new(),
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}
