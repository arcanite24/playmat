//! Furygale Flocking: "For each opponent, create two 3/3 blue and red Elemental creature tokens with flying that attack
//! that opponent this turn if able. They gain haste until end of turn."

use super::*;
use crate::card::{Color, TokenDef};
use crate::state::{Requirement, RequirementKind};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FurygaleFlocking.FurygaleFlockingEffect", apply),
    Handler::requirement("FurygaleFlocking.FurygaleFlockingAttackEffect", always_false, &[]),
];

fn always_false(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    let token = TokenDef {
        name: "Elemental Token".into(),
        class: "Elemental33BlueRedToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::U, Color::R],
        subtypes: vec!["Elemental".into()],
        supertypes: Vec::new(),
        power: 3,
        toughness: 3,
        abilities: vec![AbilityDef::FlyingAbility],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let token_def = Arc::new(token.card());
    for _opp in opps {
        for _ in 0..2 {
            let id = game.create_obj(Arc::clone(&token_def), you, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(id).zone == Zone::Battlefield {
                let zcc = game.obj(id).zcc;
                Arc::make_mut(&mut game.grants).push(Grant {
                    target: id,
                    zcc,
                    ability: AbilityDef::HasteAbility,
                    until_end_of_turn: true,
                    until_turn_of: None,
                });
                game.requirements.push(Requirement {
                    kind: RequirementKind::Attacks,
                    obj: (id, zcc),
                    attacker: None,
                    end_of_combat: false,
                });
            }
        }
    }
    Some(())
}
