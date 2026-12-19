//! The Legend of Yangchen // Avatar Yangchen: Chapter I: "Starting with you, each player chooses up to one permanent
//! with mana value 3 or greater from among permanents your opponents control. Exile those permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheLegendOfYangchen.TheLegendOfYangchenEffect", apply)];

/// Starting with the Saga's controller, each player chooses up to one permanent with mana value 3 or greater
/// controlled by an opponent of the Saga's controller. Then exile all chosen permanents.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller != you && game.obj(id).def.mana_value() >= 3)
        .collect();
    let mut to_exile: Vec<ObjId> = Vec::new();
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        let choice = loop {
            match ask(game, d, p, &Query::Cards { objs: candidates.clone(), required: false }) {
                Answer::Obj(o) if candidates.contains(&o) => break Some(o),
                Answer::Bool(_) => break None,
                Answer::Stop => return None,
                _ => {}
            }
        };
        if let Some(o) = choice {
            if !to_exile.contains(&o) {
                to_exile.push(o);
            }
        }
    }
    for o in to_exile {
        game.move_to(o, Zone::Exile);
    }
    Some(())
}
