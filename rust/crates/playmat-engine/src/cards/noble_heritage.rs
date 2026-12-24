//! Noble Heritage: "Commander creatures you own have 'When this creature enters and at the beginning of your upkeep,
//! each player may put two +1/+1 counters on a creature they control. For each opponent who does, you gain protection
//! from that player until your next turn.'"

use super::*;
use crate::card::{AbilityDef, Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "NobleHeritage.NobleHeritageTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new NobleHeritageEffect(), new EntersBattlefieldTriggeredAbility(null), new BeginningOfUpkeepTriggeredAbility(null))",
        always_trigger,
    ),
    Handler::effect("NobleHeritage.NobleHeritageEffect", apply),
];

fn always_trigger(_: &Game, _: &StackItem) -> bool {
    true
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen_creatures: Vec<(Seat, ObjId)> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        if !choose_use(game, d, p, "Put two +1/+1 counters on a creature you control?")? {
            continue;
        }
        let controlled: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .collect();
        if controlled.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, p, &controlled, &controlled, 0, 1, "to add counters to")?;
        if let Some(&creature) = picked.first() {
            chosen_creatures.push((p, creature));
        }
    }
    for &(p, creature) in &chosen_creatures {
        if game.obj(creature).zone == Zone::Battlefield {
            add_counters_by(game, creature, "+1/+1", 2, Some(p));
        }
    }
    let src = cx.source_id();
    for (p, _) in chosen_creatures {
        if p == you {
            continue;
        }
        let protection = AbilityDef::ProtectionAbility {
            filter: Filter::of(vec![Pred::Controller { who: "opponent".into() }]),
            permanent_only: false,
        };
        game.player_abilities_until_next_turn.push((you, protection, src));
    }
    Some(())
}
