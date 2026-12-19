//! Curse of Vitality: "Whenever enchanted player is attacked, you gain 2 life. Each opponent attacking that player
//! does the same."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CurseOfVitality.CurseOfVitalityEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield { src.attached_to_player } else { src.lki_attached_to_player };
    let Some(enchanted) = enchanted else { return Some(()) };
    let opps = game.opponents_of(controller);
    let mut players: Vec<Seat> = Vec::new();
    for a in game.battlefield.iter().copied() {
        let o = game.obj(a);
        if o.attacking == Some(enchanted)
            && o.attacking_pw.is_none()
            && opps.contains(&o.controller)
            && !players.contains(&o.controller)
        {
            players.push(o.controller);
        }
    }
    if !players.contains(&controller) {
        players.push(controller);
    }
    for p in players {
        gain_life(game, p, 2);
    }
    Some(())
}
