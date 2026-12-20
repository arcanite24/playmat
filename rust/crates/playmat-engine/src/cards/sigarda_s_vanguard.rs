//! Sigarda's Vanguard: "Whenever Sigarda's Vanguard enters the battlefield or attacks, choose any
//! number of creatures with different powers. Those creatures gain double strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SigardasVanguard.SigardasVanguardEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|o| game.has_type(*o, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let used_powers: Vec<i32> = chosen.iter().map(|c| game.power_toughness(*c).0).collect();
        let left: Vec<ObjId> = creatures
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c) && !used_powers.contains(&game.power_toughness(*c).0))
            .collect();
        if left.is_empty() {
            break;
        }
        let q = Query::Target { players: Vec::new(), objs: left.clone(), required: false };
        match ask(game, d, you, &q) {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => chosen.push(o),
            Answer::Stop => return None,
            Answer::Unknown => continue,
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    for c in chosen {
        grant(game, c, &AbilityDef::DoubleStrikeAbility);
    }
    Some(())
}
