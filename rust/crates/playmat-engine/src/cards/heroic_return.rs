//! Heroic Return: "This spell costs {2} less to cast if a creature is attacking you. Return target creature card
//! from your graveyard to the battlefield. If a Hero enters this way, it enters with two additional +1/+1 counters
//! on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeroicReturn.HeroicReturnEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut marked: Vec<(ObjId, u32)> = Vec::new();
    for id in cx.objs(0) {
        if game.obj(id).zone == Zone::Graveyard
            && game.has_type(id, CardType::Creature)
            && game.has_subtype(id, "Hero")
        {
            let zcc = game.obj(id).zcc;
            game.enter_counters.push((id, zcc, 2));
            marked.push((id, zcc));
        }
    }
    let ret = EffectDef::ReturnFromGraveyardToBattlefieldTargetEffect {
        tapped: false,
        owner: false,
        from_exile: false,
        transformed: false,
        counters: None,
        attacking: false,
    };
    cx.run(game, d, &[ret]);
    for (id, zcc) in marked {
        game.enter_counters.retain(|(o, z, _)| !(*o == id && *z == zcc));
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
