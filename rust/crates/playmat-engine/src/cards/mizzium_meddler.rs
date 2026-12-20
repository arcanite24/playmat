//! `ChangeATargetOfTargetSpellAbilityToSourceEffect`: "change a target of target spell or ability to {this}"
//! (Mizzium Meddler).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ChangeATargetOfTargetSpellAbilityToSourceEffect", apply)];

fn target_name(game: &Game, t: Target) -> String {
    match t {
        Target::Obj(o) => log::object(game, o),
        Target::Player(p) => log::player(p),
    }
}

/// Changes one legal target of the targeted spell or ability on the stack to the source object.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(target_stack_obj) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().rposition(|i| i.card == target_stack_obj) else { return Some(()) };
    let item = game.stack[at].clone();
    let defs = item_target_defs(game, &item);
    let mut targets = item.targets.clone();
    let mut target_zccs = item.target_zcc.clone();
    let src_target = Target::Obj(src);
    let src_zcc = target_zcc(game, src_target);
    let src_log = log::object(game, src);
    let stack_log = log::object(game, item.card);

    let mut old_target_name: Option<String> = None;
    let mut two_times_target = false;

    if targets.len() == 1 && targets[0].len() == 1 {
        let old_t = targets[0][0];
        if old_t == src_target {
            return Some(());
        }
        if let Some(tdef) = defs.first() {
            let (_, legal_objs) = possible_targets(game, item.controller, tdef, Some(item.card));
            if legal_objs.contains(&src) {
                old_target_name = Some(target_name(game, old_t));
                targets[0][0] = src_target;
                if let Some(z) = target_zccs.get_mut(0).and_then(|zs| zs.get_mut(0)) {
                    *z = src_zcc;
                }
            }
        }
    } else {
        let first_name = targets.iter().flatten().next().map(|&t| target_name(game, t));
        loop {
            let mut valid_targets = false;
            'outer: for (k, tdef) in defs.iter().enumerate() {
                let Some(group) = targets.get(k).cloned() else { continue };
                let (_, legal_objs) = possible_targets(game, item.controller, tdef, Some(item.card));
                for (n, &t) in group.iter().enumerate() {
                    if t != src_target && group.contains(&src_target) {
                        two_times_target = true;
                        continue;
                    }
                    if legal_objs.contains(&src) {
                        valid_targets = true;
                        if let Some(ref name) = first_name {
                            let msg = format!("Change target from {name} to {src_log}?");
                            if choose_use(game, d, you, &msg)? {
                                old_target_name = Some(target_name(game, t));
                                if let Some(slot) = targets.get_mut(k).and_then(|gs| gs.get_mut(n)) {
                                    *slot = src_target;
                                }
                                if let Some(z) = target_zccs.get_mut(k).and_then(|zs| zs.get_mut(n)) {
                                    *z = src_zcc;
                                }
                                break 'outer;
                            }
                        }
                    }
                }
            }
            if old_target_name.is_some() || !valid_targets {
                break;
            }
        }
    }

    if let Some(old_name) = old_target_name {
        if let Some(s) = Arc::make_mut(&mut game.stack).get_mut(at) {
            s.targets = targets;
            s.target_zcc = target_zccs;
        }
        if log::kept(game) {
            log::inform(game, format!("{src_log}: Changed target of {stack_log} from {old_name} to {src_log}"));
        }
    } else if two_times_target {
        if log::kept(game) {
            log::inform(
                game,
                format!(
                    "{src_log}: Target not changed to {src_log} because its not valid to target it twice for {stack_log}"
                ),
            );
        }
    } else if log::kept(game) {
        log::inform(
            game,
            format!("{src_log}: Target not changed to {src_log} because its no valid target for {stack_log}"),
        );
    }
    Some(())
}
