//! Namor, Atlantean King: "Flying. Whenever you cast a noncreature spell, create a 1/1 blue Merfolk creature token.
//! Whenever Namor attacks a player who has more life than you, other creatures you control attacking that player get
//! +2/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "NamorAtlanteanKing.NamorAtlanteanKingTriggeredAbility",
        "new AttacksTriggeredAbility(new NamorAtlanteanKingEffect(), false, \"\", SetTargetPointer.PLAYER)",
        attacks_more_life_player,
    ),
    Handler::effect("NamorAtlanteanKing.NamorAtlanteanKingEffect", boost_other_attackers),
];

fn attacks_more_life_player(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let attacker = game.obj(item.card);
    attacker.attacking_pw.is_none()
        && attacker
            .attacking
            .is_some_and(|p| p != item.controller && game.player(p).life > game.player(item.controller).life)
}

fn boost_other_attackers(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(defending) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            p != src
                && !o.phased_out
                && o.controller == you
                && game.has_type(p, CardType::Creature)
                && o.attacking_pw.is_none()
                && o.attacking == Some(defending)
        })
        .collect();
    for p in targets {
        boost(game, p, 2, 0, Duration::EndOfTurn);
    }
    Some(())
}
