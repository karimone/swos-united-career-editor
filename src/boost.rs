use crate::{
    players::{self, PRICES},
    save::{Player, PlayerEdit},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    Modest,
    #[default]
    Balanced,
    Strong,
}
impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Modest => "Modest · survival",
            Self::Balanced => "Balanced · competitive",
            Self::Strong => "Strong · promotion push",
        }
    }
    fn percentile(self) -> f64 {
        match self {
            Self::Modest => 0.25,
            Self::Balanced => 0.5,
            Self::Strong => 0.75,
        }
    }
    fn relative(self) -> (f64, f64) {
        match self {
            Self::Modest => (1.10, 1.20),
            Self::Balanced => (1.20, 1.45),
            Self::Strong => (1.35, 1.80),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Peer {
    pub position: i64,
    pub skills: [i64; 7],
    pub price: i64,
}
#[derive(Clone, Debug, Default)]
pub struct League {
    pub teams: Vec<Vec<Peer>>,
}
#[derive(Clone, Debug, Default)]
pub struct Benchmarks {
    pub current: Option<i64>,
    pub leagues: BTreeMap<i64, League>,
    pub club_names: BTreeMap<i64, Vec<String>>,
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub edits: BTreeMap<usize, PlayerEdit>,
    pub value_before: i64,
    pub value_after: i64,
    pub skills_before: f64,
    pub skills_after: f64,
    pub peer_teams: usize,
    pub fallback_roles: usize,
}
pub fn value(code: i64) -> Option<i64> {
    let code = usize::try_from(code).ok()?;
    // Code 0 represents a price below 25k; use its midpoint for estimates.
    PRICES
        .get(code)
        .map(|v| if code == 0 { 12_500 } else { *v })
}
fn quantile(mut xs: Vec<f64>, q: f64) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(f64::total_cmp);
    let i = q * (xs.len() - 1) as f64;
    let lo = i.floor() as usize;
    let hi = i.ceil() as usize;
    Some(xs[lo] + (xs[hi] - xs[lo]) * (i - lo as f64))
}
fn sum_skills(skills: &[i64; 7]) -> f64 {
    players::skill_total(skills) as f64
}
fn price_code(old: i64, multiplier: f64, cap: i64) -> i64 {
    // Never lower an existing above-cap goalkeeper. No new boost above that cap.
    if old >= cap || multiplier <= 1.0 {
        return old;
    }
    let target = value(old).unwrap_or(0) as f64 * multiplier;
    // nearest tier, but only if within cap; don't force a discrete jump.
    (old..=cap)
        .min_by(|&a, &b| {
            (value(a).unwrap_or(0) as f64 - target)
                .abs()
                .total_cmp(&(value(b).unwrap_or(0) as f64 - target).abs())
        })
        .unwrap_or(old)
}
fn scale_skills(skills: [i64; 7], factor: f64) -> [i64; 7] {
    // Scale the existing profile. Zero skills remain zero; round as a team total,
    // then allocate remaining points to the largest fractional skill deficits.
    let effective = skills.map(players::skill_level);
    let targets = effective.map(|v| (v as f64 * factor).min(7.0));
    let mut out = targets.map(|v| v.floor() as i64);
    let total = targets.iter().sum::<f64>().round() as i64;
    let mut left = total - out.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..7).collect();
    order.sort_by(|&a, &b| {
        (targets[b] - out[b] as f64)
            .total_cmp(&(targets[a] - out[a] as f64))
            .then_with(|| effective[b].cmp(&effective[a]))
    });
    for i in order {
        if left <= 0 {
            break;
        }
        if out[i] < 7 && effective[i] > 0 {
            out[i] += 1;
            left -= 1;
        }
    }
    for i in 0..7 {
        out[i] |= skills[i] & 8;
    }
    out
}

// Preserve strengths and role profile while allowing a zero-skill player to improve.
fn grow_to(position: i64, skills: [i64; 7], target: i64) -> [i64; 7] {
    let current = players::skill_total(&skills);
    let target = target.clamp(current, 49);
    let mut next = scale_skills(skills, (target as f64 / current.max(1) as f64).max(1.0));
    let mut order = match position {
        1 | 2 | 3 => [3, 2, 5, 0, 4, 1, 6],
        4 | 5 => [5, 4, 0, 1, 6, 2, 3],
        6 => [0, 4, 3, 5, 1, 2, 6],
        _ => [6, 1, 2, 5, 4, 0, 3],
    };
    order.sort_by_key(|&i| std::cmp::Reverse(players::skill_level(skills[i])));
    while players::skill_total(&next) < target {
        let mut changed = false;
        for i in order {
            if players::skill_level(next[i]) < 7 {
                next[i] += 1;
                changed = true;
                if players::skill_total(&next) >= target {
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }
    next
}
// One level at a time, preserving the effective skill profile and raw high bits.
pub fn individual(position: i64, edit: &PlayerEdit) -> Option<PlayerEdit> {
    step(position, edit, true)
}

pub fn step(position: i64, edit: &PlayerEdit, up: bool) -> Option<PlayerEdit> {
    if !(0..=7).contains(&position)
        || !(0..=49).contains(&edit.price)
        || edit.skills.iter().any(|v| !(0..=15).contains(v))
    {
        return None;
    }
    let mut next = edit.clone();
    if position == 0 {
        let cap = players::price_cap(position);
        next.price = if up {
            if edit.price < cap {
                edit.price + 1
            } else {
                edit.price
            }
        } else {
            (edit.price - 1).max(0).min(cap)
        };
    } else {
        let current = players::skill_total(&edit.skills);
        let stars = players::ability_stars(position, &edit.skills, edit.price);
        if !up {
            let target = players::previous_skill_target(stars).min(current);
            next.skills = scale_skills(edit.skills, target as f64 / current.max(1) as f64);
            return (next.skills != edit.skills).then_some(next);
        }
        let target = players::next_skill_target(stars);
        next.skills = grow_to(position, edit.skills, target);
    }
    (next.price != edit.price || next.skills != edit.skills).then_some(next)
}

#[cfg(test)]
pub fn plan(players: &[Player], league: Option<&League>, level: Level) -> Result<Plan, String> {
    plan_with_options(players, league, level, true, false)
}
pub fn plan_with_options(
    players: &[Player],
    league: Option<&League>,
    level: Level,
    adjust_prices: bool,
    single_club: bool,
) -> Result<Plan, String> {
    let min_clubs = if single_club { 1 } else { 3 };
    if let Some(l) = league {
        if l.teams.len() < min_clubs {
            return Err(if single_club {
                "The selected database club has too few valid players."
            } else {
                "At least three distinct opponent clubs are needed for a benchmark."
            }
            .into());
        }
    }
    if players.iter().any(|p| {
        !(0..=7).contains(&p.position)
            || value(p.price).is_none()
            || p.skills.iter().any(|v| !(0..=15).contains(v))
    }) {
        return Err("The squad contains unsupported positions, skills or price codes. No boost was generated.".into());
    }
    let relative = level.relative();
    let mut factors = BTreeMap::new();
    let mut skill_gaps = BTreeMap::new();
    let mut fallback_roles = 0;
    for role in 0..=7 {
        let mut own: Vec<_> = players
            .iter()
            .filter(|p| p.position == role && !p.reserve)
            .collect();
        if own.is_empty() {
            own = players.iter().filter(|p| p.position == role).collect();
        }
        if own.is_empty() {
            continue;
        }
        let own_skill = quantile(own.iter().map(|p| sum_skills(&p.skills)).collect(), 0.5).unwrap();
        let own_price = quantile(
            own.iter().map(|p| value(p.price).unwrap() as f64).collect(),
            0.5,
        )
        .unwrap();
        let (mut sf, mut pf) = relative;
        if let Some(l) = league {
            let mut skill_medians = Vec::new();
            let mut price_medians = Vec::new();
            let within_club_percentile = if single_club { level.percentile() } else { 0.5 };
            for t in &l.teams {
                let role_peers: Vec<_> = t.iter().filter(|p| p.position == role).collect();
                if let Some(v) = quantile(
                    role_peers.iter().map(|p| sum_skills(&p.skills)).collect(),
                    within_club_percentile,
                ) {
                    skill_medians.push(v);
                }
                if let Some(v) = quantile(
                    role_peers
                        .iter()
                        .filter_map(|p| value(p.price).map(|v| v as f64))
                        .collect(),
                    within_club_percentile,
                ) {
                    price_medians.push(v);
                }
            }
            // A sparse role uses explicitly reported relative growth, not an invented league median.
            if skill_medians.len() >= min_clubs && price_medians.len() >= min_clubs {
                let q = level.percentile();
                let target = quantile(skill_medians, q).unwrap();
                skill_gaps.insert(role, (target - own_skill).max(0.0));
                sf = (target / own_skill.max(1.0)).max(1.0);
                pf = (quantile(price_medians, q).unwrap() / own_price.max(1.0)).max(1.0);
            } else {
                fallback_roles += 1;
            }
        }
        // Safeguards against stale or exceptionally large gaps in the saved data.
        factors.insert(role, (sf.clamp(1.0, 2.0), pf.clamp(1.0, 4.0)));
    }
    let mut result = Plan {
        edits: BTreeMap::new(),
        value_before: 0,
        value_after: 0,
        skills_before: 0.0,
        skills_after: 0.0,
        peer_teams: league.map_or(0, |l| l.teams.len()),
        fallback_roles,
    };
    let mut outfield = 0;
    for (i, p) in players.iter().enumerate() {
        let (sf, pf) = factors[&p.position];
        let growth = if p.reserve { 0.65 } else { 1.0 };
        let sf = 1.0 + (sf - 1.0) * growth;
        let pf = 1.0 + (pf - 1.0) * growth;
        let skills = if p.position == 0 {
            p.skills
        } else if let Some(gap) = skill_gaps.get(&p.position) {
            let current = players::skill_total(&p.skills);
            let desired = current + (*gap * growth).round() as i64;
            // Allow up to seven new points for weak/zero players, otherwise at most 2× per pass.
            grow_to(
                p.position,
                p.skills,
                desired.min((current * 2).max(current + 7)).min(49),
            )
        } else {
            scale_skills(p.skills, sf)
        };
        let cap = if p.position == 0 { 40 } else { 48 }; // 40 = €4.5M; 48 = €15M.
        let price = if p.position == 0 || adjust_prices {
            price_code(p.price, pf, cap)
        } else {
            p.price
        };
        // Never auto-edit loan/trial/special status slots.
        let (skills, price) = if players::special_status(p.form, p.flags).is_some() {
            (p.skills, p.price)
        } else {
            (skills, price)
        };

        result.value_before += value(p.price).unwrap();
        result.value_after += value(price).unwrap();
        if p.position != 0 {
            result.skills_before += sum_skills(&p.skills);
            result.skills_after += sum_skills(&skills);
            outfield += 1;
        }
        if skills != p.skills || price != p.price {
            result.edits.insert(i, PlayerEdit { skills, price });
        }
    }
    if outfield > 0 {
        result.skills_before /= outfield as f64;
        result.skills_after /= outfield as f64;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(position: i64, reserve: bool, price: i64, skills: [i64; 7]) -> Player {
        Player {
            name: "test".into(),
            shirt: 1,
            reserve,
            injury: 0,
            status: 0,
            position,
            cards: 0,
            skills,
            price,
            nationality: None,
            form: None,
            flags: 0,
            weekly_wage: None,
            goals: None,
        }
    }
    #[test]
    fn individual_boost_preserves_flags_and_caps() {
        let start = PlayerEdit {
            skills: [0, 8, 11, 4, 9, 6, 15],
            price: 20,
        };
        let next = individual(7, &start).unwrap();
        assert!(
            players::ability_stars(7, &next.skills, next.price)
                > players::ability_stars(7, &start.skills, start.price)
        );
        assert_eq!(next.price, start.price);
        let down = step(7, &next, false).unwrap();
        assert_eq!(down.price, start.price);
        assert!(players::skill_total(&down.skills) < players::skill_total(&next.skills));
        assert!(down
            .skills
            .iter()
            .zip(start.skills)
            .all(|(a, b)| a & 8 == b & 8));
        for (a, b) in start.skills.iter().zip(next.skills.iter()) {
            assert_eq!(a & 8, b & 8);
            assert!(players::skill_level(*b) >= players::skill_level(*a));
        }
        let keeper = PlayerEdit {
            skills: [0; 7],
            price: 39,
        };
        let k = individual(0, &keeper).unwrap();
        assert_eq!(k.price, 40);
        assert_eq!(k.skills, keeper.skills);
        assert!(individual(0, &k).is_none());
        assert_eq!(step(0, &k, false).unwrap().price, 39);
        assert!(individual(
            7,
            &PlayerEdit {
                skills: [15; 7],
                price: 48
            }
        )
        .is_none());
    }
    #[test]
    fn relative_boost_preserves_roles_and_caps() {
        let ps = vec![
            player(7, false, 20, [4, 5, 0, 3, 8, 12, 15]),
            player(7, true, 20, [4, 5, 0, 3, 8, 12, 15]),
            player(0, false, 39, [0; 7]),
            player(0, false, 49, [0; 7]),
        ];
        let r = plan(&ps, None, Level::Strong).unwrap();
        let e = &r.edits[&0];
        let re = &r.edits[&1];
        assert!(players::skill_total(&e.skills) > players::skill_total(&re.skills));
        assert_eq!(e.skills[2], 0);
        assert_eq!(e.skills[6], 15);
        assert_eq!(r.edits[&2].price, 40);
        assert_eq!(r.edits[&2].skills, [0; 7]);
        assert!(!r.edits.contains_key(&3));
    }
    #[test]
    fn benchmark_never_downgrades_and_rejects_sparse_league() {
        let p = player(7, false, 40, [10; 7]);
        let t = vec![Peer {
            position: 7,
            skills: [2; 7],
            price: 3,
        }];
        assert!(plan(
            &[p.clone()],
            Some(&League {
                teams: vec![t.clone()]
            }),
            Level::Balanced
        )
        .is_err());
        let l = League {
            teams: vec![t.clone(), t.clone(), t],
        };
        let r = plan(&[p], Some(&l), Level::Balanced).unwrap();
        assert!(r.edits.is_empty());
        assert_eq!(r.skills_before, r.skills_after);
    }
    #[test]
    fn database_benchmark_improves_zero_skill_players_gradually() {
        let p = player(7, false, 1, [0; 7]);
        let l = League {
            teams: vec![vec![Peer {
                position: 7,
                skills: [5; 7],
                price: 15,
            }]],
        };
        let result = plan_with_options(&[p], Some(&l), Level::Balanced, false, true).unwrap();
        assert_eq!(players::skill_total(&result.edits[&0].skills), 7);
        assert_eq!(result.edits[&0].price, 1);
    }
    #[test]
    fn explicit_club_reference_can_preserve_outfield_price() {
        let p = player(7, false, 10, [3; 7]);
        let t = vec![Peer {
            position: 7,
            skills: [6; 7],
            price: 20,
        }];
        let l = League { teams: vec![t] };
        let result = plan_with_options(&[p], Some(&l), Level::Balanced, false, true).unwrap();
        assert_eq!(result.edits[&0].skills, [6; 7]);
        assert_eq!(result.edits[&0].price, 10);
    }
    #[test]
    fn strong_benchmark_grows_to_capped_target() {
        let p = player(7, false, 10, [3; 7]);
        let t = vec![Peer {
            position: 7,
            skills: [6; 7],
            price: 20,
        }];
        let l = League {
            teams: vec![t.clone(), t.clone(), t],
        };
        let r = plan(&[p], Some(&l), Level::Balanced).unwrap();
        assert_eq!(r.edits[&0].skills, [6; 7]);
        assert!(r.edits[&0].price > 10);
        assert_eq!(r.peer_teams, 3);
        assert_eq!(r.fallback_roles, 0);
    }
}
