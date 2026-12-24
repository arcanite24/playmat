//! Jabba the Hutt: "Defender. {T}: Put a bounty counter on target creature. {R}, {T}: Create a tapped 4/4 red Hunter
//! creature token. It fights target creature an opponent controls with a bounty counter on it. Activate only as a
//! sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JabbaTheHutt.JabbaTheHuttEffect", apply).tokens(&["HunterToken"]),
];

/// Creates a tapped 4/4 red Hunter creature token, then has it fight the targeted opponent's creature if both are
/// still creatures on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.objs.len();
    let create = EffectDef::CreateTokenEffect {
        token: cx.tokens[0].clone(),
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: true,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[create]);
    if d.stopped() {
        return None;
    }
    let Some(token) = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .find(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
    else {
        return Some(());
    };
    let Some(target) = cx.obj(0) else { return Some(()) };
    let creature = |g: &Game, o: ObjId| g.obj(o).zone == Zone::Battlefield && g.has_type(o, CardType::Creature);
    if creature(game, token) && creature(game, target) {
        let pb = game.power_toughness(target).0;
        let pa = game.power_toughness(token).0;
        deal_damage(game, target, Target::Obj(token), pb, false);
        let pa = pa.min(fight_lethal(game, target, token));
        deal_damage(game, token, Target::Obj(target), pa, false);
        fire_fight_triggers(game, token, target);
    }
    Some(())
}
