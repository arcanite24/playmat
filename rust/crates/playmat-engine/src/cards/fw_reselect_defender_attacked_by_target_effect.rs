//! ReselectDefenderAttackedByTargetEffect: reselects which player, planeswalker, or battle each targeted attacking
//! creature (or each attacking creature when `each` is true) is attacking.

use super::*;

pub const HANDLERS: &[Handler] = &[
    // Arg 1 uses `one_of:true|false` instead of `bool` because card_handlers.py requires exact arity when all args
    // are `bool`, and cards call both the 1-arg (Portal Mage, Misleading Signpost) and 2-arg (Windshaper Planetar)
    // constructors.
    Handler::effect("ReselectDefenderAttackedByTargetEffect", apply).args(&["bool", "one_of:true|false"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let include_permanents = cx.args.first().map(|s| s.as_str()) == Some("true");
    let each = cx.args.get(1).map(|s| s.as_str()) == Some("true");

    let attackers: Vec<ObjId> = if each {
        game.battlefield
            .iter()
            .copied()
            .filter(|&id| {
                !game.obj(id).phased_out
                    && game.obj(id).attacking.is_some()
                    && game.has_type(id, CardType::Creature)
            })
            .collect()
    } else {
        cx.objs(0)
    };

    for attacker in attackers {
        let (cur_def, cur_pw, atk_controller) = {
            let o = game.obj(attacker);
            if o.zone != Zone::Battlefield || o.phased_out {
                continue;
            }
            let Some(def) = o.attacking else { continue };
            (def, o.attacking_pw, o.controller)
        };

        // 508.7c: must be an opponent of the attacking creature's controller, or a planeswalker/battle they defend.
        let attackable = game.attackable_opponents(atk_controller);
        if attackable.is_empty() {
            continue;
        }
        let mut pws: Vec<ObjId> = Vec::new();
        if include_permanents {
            pws.extend(game.battlefield.iter().copied().filter(|&p| {
                !game.obj(p).phased_out
                    && attackable.contains(&game.obj(p).controller)
                    && game.has_type(p, CardType::Planeswalker)
            }));
            pws.extend(game.battlefield.iter().copied().filter(|&b| {
                !game.obj(b).phased_out
                    && game.has_type(b, CardType::Battle)
                    && game.obj(b).protector.is_some_and(|p| attackable.contains(&p))
            }));
        }

        let (new_def, new_pw) = if attackable.len() == 1 && pws.is_empty() {
            (attackable[0], None)
        } else {
            loop {
                game.asking_defender = true;
                let answer = ask(
                    game,
                    d,
                    controller,
                    &Query::Target { players: attackable.clone(), objs: pws.clone(), required: true },
                );
                game.asking_defender = false;
                match answer {
                    Answer::Player(p) if attackable.contains(&p) => break (p, None),
                    Answer::Obj(o) if pws.contains(&o) => {
                        let def = if game.has_type(o, CardType::Battle) {
                            game.obj(o).protector.unwrap_or(attackable[0])
                        } else {
                            game.obj(o).controller
                        };
                        break (def, Some((o, game.obj(o).zcc)));
                    }
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            }
        };

        if (new_def, new_pw) != (cur_def, cur_pw) {
            let o = game.obj_mut(attacker);
            o.attacking = Some(new_def);
            o.attacking_pw = new_pw;
            if log::kept(game) {
                let attacked = match new_pw {
                    Some((pw, _)) => log::object(game, pw),
                    None => log::player(new_def),
                };
                let line = format!("{} now attacks {attacked}", log::object(game, attacker));
                log::inform(game, line);
            }
        }
    }

    Some(())
}
