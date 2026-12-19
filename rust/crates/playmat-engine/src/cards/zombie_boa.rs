//! Zombie Boa: "{1}{B}: Choose a color. Whenever Zombie Boa becomes blocked by a creature of that color this turn,
//! destroy that creature. Activate only as a sorcery."

use super::*;
use crate::card::{AbilityDef, Color, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("ZombieBoa.ZombieBoaEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Prompts for a color, logs the choice, and grants this creature a trigger until end of turn that destroys any
/// creature of that color that blocks it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
    };
    let color = Color::ALL[k];
    log::inform(game, format!("{} chooses {}", log::player(you), NAMES[k]));
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::BlockerDeclared {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Color { c: color }]),
            blocks: false,
            blocked: true,
        },
        effects: vec![EffectDef::DestroyTargetEffect],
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
        rule: "Whenever {this} becomes blocked by a creature of that color this turn, destroy that creature".into(),
    };
    let old = game.obj(src).def.clone();
    let mut def = (*old).clone();
    def.abilities.push(ability);
    let ob = game.obj_mut(src);
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    ob.def = Arc::new(def);
    Some(())
}
