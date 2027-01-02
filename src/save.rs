use crate::boost::{Benchmarks, Peer};
use crate::json::{self, Node, Result};
use crate::{
    finance::{self, Finance, Projection, WagePlan},
    players,
};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SKILLS: [&str; 7] = [
    "passing",
    "velocity",
    "heading",
    "tackling",
    "control",
    "speed",
    "finishing",
];
#[derive(Clone, Debug)]
pub struct Player {
    pub name: String,
    pub shirt: i64,
    pub reserve: bool,
    pub injury: i64,
    pub status: i64,
    pub position: i64,
    pub cards: i64,
    pub skills: [i64; 7],
    pub price: i64,
    pub nationality: Option<i64>,
    pub form: Option<i64>,
    pub flags: i64,
    pub weekly_wage: Option<i64>,
    pub goals: Option<[i64; 4]>,
}
#[derive(Default, Clone)]
pub struct Cheats {
    pub balance: Option<i64>,
    pub heal: bool,
    pub reset_form: bool,
    pub cards: bool,
    pub transfers: Option<i64>,
    pub ffp: bool,
    pub player_edits: BTreeMap<usize, PlayerEdit>,
    pub shirt_edits: BTreeMap<usize, i64>,
    pub recover_players: std::collections::BTreeSet<usize>,
    pub reset_form_players: std::collections::BTreeSet<usize>,
    pub weekly_cost_limit: Option<i64>,
    pub recalculate_wages: bool,
}
impl Player {
    pub fn unavailable(&self) -> bool {
        self.injury != 0 || self.status != 0
    }
}
#[derive(Clone, Debug)]
pub struct PlayerEdit {
    pub skills: [i64; 7],
    pub price: i64,
}
pub struct Save {
    pub path: PathBuf,
    source: String,
    root: Node,
    pub club: String,
    pub balance: i64,
    pub quota: i64,
    pub ffp: bool,
    pub players: Vec<Player>,
    pub ignored_slots: usize,
    pub boost_benchmarks: Benchmarks,
    pub finance: Option<Finance>,
}
fn field<'a>(n: &'a Node, k: &str) -> Result<&'a Node> {
    n.get(k).ok_or_else(|| format!("Missing field: {k}"))
}
fn int(n: &Node, k: &str, s: &str) -> Result<i64> {
    field(n, k)?
        .int(s)
        .ok_or_else(|| format!("Expected integer: {k}"))
}
fn arr<'a>(n: &'a Node, k: &str) -> Result<&'a [Node]> {
    field(n, k)?
        .array()
        .ok_or_else(|| format!("Expected array: {k}"))
}
fn text<'a>(n: &'a Node, k: &str) -> Result<&'a str> {
    field(n, k)?
        .text()
        .ok_or_else(|| format!("Expected string: {k}"))
}
fn team_players(n: &Node) -> Result<&[Node]> {
    arr(n, "players")
}
fn player_nodes<'a>(root: &'a Node, source: &str) -> Result<(Vec<(&'a Node, bool)>, usize)> {
    let p = team_players(field(root, "career_team")?)?;
    let reserves = arr(root, "career_team_reserves")?;
    let mut out: Vec<_> = p.iter().map(|p| (p, false)).collect();
    out.extend(reserves.iter().map(|p| (p, true)));
    // The game keeps fixed-size storage. Names beyond career_num_players are
    // stale slots, not squad members (confirmed in SALUZZO and national careers).
    let mut ignored = 0;
    if let Some(count) = root
        .get("career_scalars")
        .and_then(|n| n.get("career_num_players"))
    {
        let count = count
            .int(source)
            .and_then(|v| usize::try_from(v).ok())
            .filter(|v| *v <= out.len())
            .ok_or("Invalid career_num_players")?;
        ignored = out[count..].iter().filter(|(n, _)| active(n)).count();
        out.truncate(count);
    }
    Ok((out, ignored))
}
fn active(n: &Node) -> bool {
    n.get("player_name")
        .and_then(Node::text)
        .is_some_and(|v| !v.trim().is_empty() && !v.starts_with("*ERR*"))
}
fn collect_benchmarks(root: &Node, source: &str) -> Benchmarks {
    let mut b = Benchmarks::default();
    let Some(team) = root.get("career_team").and_then(|n| n.get("team")) else {
        return b;
    };
    let Ok(country) = int(team, "country_number", source) else {
        return b;
    };
    let Ok(own_id) = int(team, "global_team_number", source) else {
        return b;
    };
    b.current = root
        .get("career_scalars")
        .and_then(|n| int(n, "career_team_league", source).ok())
        .or_else(|| int(team, "league", source).ok());
    let mut seen = std::collections::BTreeSet::new();
    for key in ["selected_teams", "selected_teams_parked", "tmd_teams"] {
        let Some(teams) = root.get(key).and_then(Node::array) else {
            continue;
        };
        for t in teams {
            let Some(meta) = t.get("team") else {
                continue;
            };
            let (Ok(c), Ok(id), Ok(league)) = (
                int(meta, "country_number", source),
                int(meta, "global_team_number", source),
                int(meta, "league", source),
            ) else {
                continue;
            };
            if country != c || id == own_id || seen.contains(&id) || id < 0 || league < 0 {
                continue;
            }
            let Ok(nodes) = team_players(t) else {
                continue;
            };
            let mut peers = Vec::new();
            for n in nodes.iter().filter(|n| active(n)) {
                let (Ok(position), Ok(price)) =
                    (int(n, "position", source), int(n, "price", source))
                else {
                    continue;
                };
                let mut skills = [0; 7];
                let mut valid = true;
                for (i, k) in SKILLS.iter().enumerate() {
                    match int(n, k, source) {
                        Ok(v) if (0..=15).contains(&v) => skills[i] = v,
                        _ => {
                            valid = false;
                            break;
                        }
                    }
                }
                if valid && (0..=7).contains(&position) && (0..=49).contains(&price) {
                    peers.push(Peer {
                        position,
                        skills,
                        price,
                    });
                }
            }
            if peers.len() >= 11 {
                seen.insert(id);
                b.leagues.entry(league).or_default().teams.push(peers);
                if let Ok(name) = text(meta, "team_name") {
                    b.club_names
                        .entry(league)
                        .or_default()
                        .push(name.to_owned());
                }
            }
        }
    }
    b.leagues.retain(|_, l| l.teams.len() >= 3);
    b
}
impl Save {
    pub fn open(path: &Path) -> Result<Self> {
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 64 * 1024 * 1024 {
            return Err("Save exceeds 64 MiB".into());
        }
        let source = fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::from_source(path.to_path_buf(), source)
    }
    pub fn from_source(path: PathBuf, source: String) -> Result<Self> {
        let root = json::parse(&source)?;
        if int(&root, "schema_version", &source)? != 3 || text(&root, "file_kind")? != "career" {
            return Err("Only SWOS United JSON schema 3 career saves are supported".into());
        }
        let scalars = field(&root, "career_scalars")?;
        let balance = int(scalars, "new_balance", &source)?;
        int(scalars, "old_balance", &source)?;
        let quota = int(scalars, "season_transfer_quota", &source)?;
        let ffp = int(field(&root, "ffp")?, "on", &source)? != 0;
        let club = text(field(field(&root, "career_team")?, "team")?, "team_name")?.to_owned();
        let mut players = Vec::new();
        let (nodes, ignored_slots) = player_nodes(&root, &source)?;
        let wages = scalars
            .get("weekly_wage_by_player_index")
            .and_then(Node::array);
        for (slot, (n, reserve)) in nodes
            .into_iter()
            .enumerate()
            .filter(|(_, (n, _))| active(n))
        {
            let mut skills = [0; 7];
            for (i, k) in SKILLS.iter().enumerate() {
                skills[i] = int(n, k, &source)?;
            }
            players.push(Player {
                name: text(n, "player_name")?.to_owned(),
                shirt: int(n, "shirt_number", &source)?,
                reserve,
                injury: int(n, "injury", &source)?,
                status: int(n, "status_bucket", &source)?,
                position: int(n, "position", &source)?,
                cards: int(n, "cards", &source)?,
                skills,
                price: int(n, "price", &source)?,
                nationality: n.get("nationality").and_then(|v| v.int(&source)),
                form: n.get("form").and_then(|v| v.int(&source)),
                flags: n.get("flags").and_then(|v| v.int(&source)).unwrap_or(0),
                weekly_wage: wages.and_then(|a| a.get(slot)).and_then(|v| v.int(&source)),

                goals: n.get("goal_stats").and_then(Node::array).and_then(|a| {
                    let values: Vec<_> = a
                        .iter()
                        .map(|v| v.int(&source))
                        .collect::<Option<Vec<_>>>()?;
                    values.try_into().ok()
                }),
            });
        }
        if players.is_empty() {
            return Err("No career players".into());
        }
        let boost_benchmarks = collect_benchmarks(&root, &source);
        let scalar = |k| scalars.get(k).and_then(|v| v.int(&source));
        let finance = if scalar("is_national_team") == Some(1) {
            None
        } else {
            scalar("total_team_value")
                .zip(scalar("team_value_divisor"))
                .map(|(total, divisor)| Finance {
                    total,
                    divisor,
                    wage_divisor: scalar("wage_scaling_divisor").unwrap_or(0),
                    weekly_wages: scalar("weekly_player_wages").unwrap_or(0),
                    weekly_running: scalar("weekly_running_costs").unwrap_or(0),
                })
        };
        Ok(Self {
            path,
            source,
            root,
            club,
            balance,
            quota,
            ffp,
            players,
            ignored_slots,
            boost_benchmarks,
            finance,
        })
    }
    pub fn projection(&self, c: &Cheats) -> Option<Projection> {
        self.finance?
            .project(self.players.iter().enumerate().map(|(i, p)| {
                let price = c.player_edits.get(&i).map_or(p.price, |v| v.price);
                let form = if (c.reset_form || c.reset_form_players.contains(&i))
                    && players::form_can_reset(p.form, p.flags)
                {
                    Some(0)
                } else {
                    p.form
                };
                players::forecast_value(price, form, p.flags)
            }))
    }
    // Wage cache is indexed by physical file slot, not the displayed lineup order.
    // Refuse ambiguous layouts rather than assigning a salary to the wrong player.
    pub fn wage_plan(&self, c: &Cheats) -> Result<WagePlan> {
        let f = self.finance.ok_or("Club finances are unavailable")?;
        let scalars = field(&self.root, "career_scalars")?;
        if int(scalars, "is_national_team", &self.source)? != 0 {
            return Err("National teams do not have wages".into());
        }
        for (key, list) in [("squad_extras", "left"), ("b_team", "called")] {
            let a = arr(field(&self.root, key)?, list)?;
            if !a.is_empty() {
                return Err("Special squad extras / B-team payroll is not supported".into());
            }
        }
        let count = usize::try_from(int(scalars, "career_num_players", &self.source)?)
            .map_err(|_| "Invalid squad count")?;
        let nodes = player_nodes(&self.root, &self.source)?.0;
        let active_slots: Vec<_> = nodes
            .iter()
            .enumerate()
            .filter(|(_, (n, _))| active(n))
            .map(|(i, _)| i)
            .collect();
        let order = arr(scalars, "current_match_players")?;
        let cache = arr(scalars, "weekly_wage_by_player_index")?;
        if count != self.players.len() || order.len() < count || cache.len() != 32 || count > 32 {
            return Err("Unsupported or incomplete wage cache".into());
        }
        let mut listed = order[..count]
            .iter()
            .map(|n| {
                n.int(&self.source)
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or("Invalid squad slot")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        listed.sort_unstable();
        if listed != active_slots || listed.iter().any(|&i| i >= cache.len()) {
            return Err("Squad slot mapping is inconsistent; wages were not changed".into());
        }
        let old = cache
            .iter()
            .map(|n| {
                n.int(&self.source)
                    .filter(|v| (0..=65535).contains(v))
                    .ok_or("Invalid stored wage")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if active_slots.iter().map(|&i| old[i]).sum::<i64>() != f.weekly_wages {
            return Err("Stored wage total does not match squad cache".into());
        }
        if finance::stock_running(f.total, f.wage_divisor) != Some(f.weekly_running) {
            return Err("Nonstandard running costs or career parameters; automatic wage repair is not supported".into());
        }
        let modifiers = scalars.get("player_form_modifiers").and_then(Node::array);
        let mut changes = Vec::new();
        let mut skipped = 0;
        let mut wages = 0;
        for (i, &slot) in active_slots.iter().enumerate() {
            let p = &self.players[i];
            let price = c.player_edits.get(&i).map_or(p.price, |e| e.price);
            let form = if (c.reset_form || c.reset_form_players.contains(&i))
                && players::form_can_reset(p.form, p.flags)
            {
                Some(0)
            } else {
                p.form
            };
            let requested = c.recalculate_wages || price != p.price || form != p.form;
            let mut wage = old[slot];
            if requested {
                let modifier = modifiers
                    .and_then(|a| a.get(slot))
                    .and_then(|v| v.int(&self.source));
                if let Some((base, pct)) = players::wage_base_k(price, form, p.flags, modifier) {
                    wage = finance::stock_wage(base, pct, f.wage_divisor)
                        .ok_or("Proposed wage exceeds supported game limits")?;
                } else {
                    skipped += 1;
                }
            }
            if wage != old[slot] {
                changes.push((slot, wage));
            }
            wages += wage;
        }
        let total = wages
            .checked_mul(f.wage_divisor)
            .ok_or("Team value overflow")?;
        let running = finance::stock_running(total, f.wage_divisor)
            .ok_or("Team value exceeds safe running-cost range")?;
        Ok(WagePlan {
            changes,
            projection: Projection {
                wages,
                running,
                team_value: total,
            },
            skipped,
        })
    }
    pub fn automatic_wages(&self, c: &Cheats) -> bool {
        self.finance.is_some() && self.financial_changes(c)
    }
    fn financial_changes(&self, c: &Cheats) -> bool {
        c.recalculate_wages
            || c.reset_form
            || !c.reset_form_players.is_empty()
            || c.player_edits
                .iter()
                .any(|(i, v)| self.players.get(*i).is_some_and(|p| p.price != v.price))
    }
    pub fn safe_divisor(&self, c: &Cheats) -> Option<i64> {
        let f = self.finance?;
        let projected = if self.financial_changes(c) {
            self.projection(c).map_or(f.total, |p| p.team_value).max(
                self.wage_plan(c)
                    .map_or(f.total, |p| p.projection.team_value),
            )
        } else {
            f.total
        };
        Some(f.required_divisor(projected))
    }
    pub fn limit_boost(&self, mut edit: PlayerEdit, i: usize, c: &Cheats) -> PlayerEdit {
        let Some(f) = self.finance else {
            return edit;
        };
        let base = c
            .player_edits
            .get(&i)
            .map_or(self.players[i].price, |e| e.price);
        if edit.price <= base {
            return edit;
        }
        let mut candidate = c.clone();
        while edit.price > base {
            candidate.player_edits.insert(i, edit.clone());
            let Some(p) = self.projection(&candidate) else {
                break;
            };
            if f.safe_for_boost(p.team_value)
                && c.weekly_cost_limit.is_none_or(|cap| p.total() <= cap)
            {
                break;
            }
            edit.price -= 1;
        }
        edit
    }
    pub fn effective_players(&self, c: &Cheats) -> Vec<Player> {
        self.players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mut p = p.clone();
                if let Some(e) = c.player_edits.get(&i) {
                    p.price = e.price;
                    p.skills = e.skills;
                }
                p
            })
            .collect()
    }
    pub fn limit_team_boost(&self, plan: &mut crate::boost::Plan, c: &Cheats) {
        let effective = self.effective_players(c);
        let mut queued = c.clone();
        for (&i, e) in plan.edits.iter_mut() {
            *e = self.limit_boost(e.clone(), i, &queued);
            queued.player_edits.insert(i, e.clone());
        }
        plan.edits
            .retain(|&i, e| e.price != effective[i].price || e.skills != effective[i].skills);
        plan.value_after = effective
            .iter()
            .enumerate()
            .map(|(i, p)| {
                crate::boost::value(plan.edits.get(&i).map_or(p.price, |e| e.price)).unwrap_or(0)
            })
            .sum();
    }
    pub fn render(&self, c: &Cheats) -> Result<(String, usize)> {
        let mut p = Patch {
            source: &self.source,
            changes: BTreeMap::new(),
        };
        let scalars = field(&self.root, "career_scalars")?;
        if self.financial_changes(c) {
            if let (Some(cap), Some(estimate)) = (c.weekly_cost_limit, self.projection(c)) {
                // Allow cost-reducing changes even where the starting squad already exceeds the cap.
                let baseline = self.projection(&Cheats::default()).map_or(0, |v| v.total());
                if estimate.total() > cap && estimate.total() > baseline {
                    return Err(format!("Estimated weekly cost €{} exceeds budget €{}. Reduce prices or raise the limit.",estimate.total(),cap));
                }
            }
        }
        if let (Some(f), Some(divisor)) = (self.finance, self.safe_divisor(c)) {
            if divisor != f.divisor {
                if !(1..=65535).contains(&divisor) {
                    return Err("Financial safety divisor is out of range".into());
                }
                p.set(scalars, "team_value_divisor", divisor)?;
            }
        }
        if c.recalculate_wages || self.automatic_wages(c) {
            match self.wage_plan(c) {
                Ok(plan) => {
                    if let (Some(cap), Some(f)) = (c.weekly_cost_limit, self.finance) {
                        if plan.projection.total() > cap
                            && plan.projection.total() > f.weekly_cost()
                        {
                            return Err(
                                "Recalculated weekly costs exceed the selected budget".into()
                            );
                        }
                    }
                    let cache = arr(scalars, "weekly_wage_by_player_index")?;
                    for (slot, wage) in plan.changes {
                        p.set_node(&cache[slot], wage)?;
                    }
                    p.set(scalars, "weekly_player_wages", plan.projection.wages)?;
                    p.set(scalars, "total_team_value", plan.projection.team_value)?;
                    p.set(scalars, "weekly_running_costs", plan.projection.running)?;
                }
                Err(err) if c.recalculate_wages => return Err(err),
                Err(_) => {} // legacy/unsupported saves: UI reports no automatic synchronization
            }
        }
        if let Some(b) = c.balance {
            if !(0..=100_000_000).contains(&b) {
                return Err("Balance must be 0–100 million".into());
            }
            let old = int(scalars, "old_balance", &self.source)?;
            let new_old = old
                .checked_add(b - self.balance)
                .ok_or("Balance overflow")?;
            if !(i32::MIN as i64..=i32::MAX as i64).contains(&new_old) {
                return Err("Previous balance outside i32 range".into());
            }
            p.set(scalars, "new_balance", b)?;
            p.set(scalars, "old_balance", new_old)?;
        }
        if let Some(q) = c.transfers {
            if !(0..=100).contains(&q) {
                return Err("Transfer quota must be 0–100".into());
            }
            p.set(scalars, "season_transfer_quota", q)?;
        }
        if c.ffp {
            let f = field(&self.root, "ffp")?;
            p.set(f, "on", 0)?;
            p.set(f, "block", 0)?;
        }
        // Existing duplicate numbers can occur in game saves. Never introduce a new
        // collision, but allow users to repair a pre-existing one or swap two numbers.
        for (&i, &number) in &c.shirt_edits {
            let player = self.players.get(i).ok_or("Unknown player index")?;
            if !(1..=99).contains(&number) {
                return Err("Shirt number must be 1–99".into());
            }
            if number != player.shirt
                && self.players.iter().enumerate().any(|(j, p)| {
                    j != i && c.shirt_edits.get(&j).copied().unwrap_or(p.shirt) == number
                })
            {
                return Err(format!("Shirt number {number} is already in use. Choose another number or queue a swap."));
            }
        }
        // Only career players are canonical. Update same-club mirrors only for unique name matches.
        let canonical: Vec<_> = player_nodes(&self.root, &self.source)?
            .0
            .into_iter()
            .filter(|(n, _)| active(n))
            .map(|(n, _)| n)
            .collect();
        let team = field(field(&self.root, "career_team")?, "team")?;
        let id = int(team, "global_team_number", &self.source)?;
        let same_club = |t: &Node| {
            t.get("team")
                .and_then(|x| x.get("global_team_number"))
                .and_then(|n| n.int(&self.source))
                == Some(id)
        };
        let mut mirrors = Vec::new();
        for key in [
            "current_team",
            "selected_teams",
            "selected_teams_parked",
            "tmd_teams",
        ] {
            if let Some(n) = self.root.get(key) {
                let teams: Vec<&Node> = n
                    .array()
                    .map(|a| a.iter().collect())
                    .unwrap_or_else(|| vec![n]);
                for t in teams {
                    if same_club(t) {
                        if let Ok(a) = team_players(t) {
                            mirrors.extend(a.iter().filter(|x| active(x)));
                        }
                    }
                }
            }
        }
        if self.root.get("current_team").is_some_and(same_club) {
            if let Some(a) = self.root.get("current_team_reserves").and_then(Node::array) {
                mirrors.extend(a.iter().filter(|x| active(x)));
            }
        }
        let before_players = p.changes.len();
        for (i, node) in canonical.iter().enumerate() {
            let name = &self.players[i].name;
            let unique = self.players.iter().filter(|x| x.name == *name).count() == 1;
            let copies = std::iter::once(*node).chain(mirrors.iter().copied().filter(|n| {
                unique && n.get("player_name").and_then(Node::text) == Some(name.as_str())
            }));
            for n in copies {
                if let Some(&number) = c.shirt_edits.get(&i) {
                    if number != self.players[i].shirt {
                        p.set(n, "shirt_number", number)?;
                    }
                }
                if c.heal || c.recover_players.contains(&i) {
                    p.set(n, "injury", 0)?;
                    p.set(n, "status_bucket", 0)?;
                }
                if c.cards {
                    p.set(n, "cards", 0)?;
                }
                // Only the confirmed per-player field, not the undocumented
                // career-wide modifier array or cached match value.
                if (c.reset_form || c.reset_form_players.contains(&i))
                    && players::form_can_reset(self.players[i].form, self.players[i].flags)
                    && players::form_can_reset(
                        n.get("form").and_then(|v| v.int(&self.source)),
                        n.get("flags")
                            .and_then(|v| v.int(&self.source))
                            .unwrap_or(0),
                    )
                {
                    p.set(n, "form", 0)?;
                }
                if let Some(e) = c.player_edits.get(&i) {
                    if self.players[i].position != 0 {
                        for ((k, v), old) in SKILLS.iter().zip(e.skills).zip(self.players[i].skills)
                        {
                            if !(0..=15).contains(&v) {
                                return Err("Skill must be 0–15".into());
                            }
                            if v != old {
                                p.set(n, k, v)?;
                            }
                        }
                    }
                    if !(0..=49).contains(&e.price) {
                        return Err("Price code must be 0–49".into());
                    }
                    if e.price != self.players[i].price {
                        p.set(n, "price", e.price)?;
                    }
                }
            }
        }
        if p.changes.len() > before_players {
            if team.get("player_values_dirty").is_some() {
                p.set(team, "player_values_dirty", 1)?;
            }
            for key in [
                "current_team",
                "selected_teams",
                "selected_teams_parked",
                "tmd_teams",
            ] {
                if let Some(n) = self.root.get(key) {
                    let list: Vec<&Node> = n
                        .array()
                        .map(|a| a.iter().collect())
                        .unwrap_or_else(|| vec![n]);
                    for t in list.into_iter().filter(|t| same_club(t)) {
                        if let Some(meta) = t
                            .get("team")
                            .filter(|t| t.get("player_values_dirty").is_some())
                        {
                            p.set(meta, "player_values_dirty", 1)?;
                        }
                    }
                }
            }
        }
        let count = p.changes.len();
        let mut result = self.source.clone();
        for (start, (end, value)) in p.changes.into_iter().rev() {
            result.replace_range(start..end, &value.to_string());
        }
        // Validate the entire rewritten document before touching disk.
        json::parse(&result)?;
        Ok((result, count))
    }
    pub fn apply(&self, c: &Cheats) -> Result<Option<(PathBuf, usize)>> {
        let (result, count) = self.render(c)?;
        if count == 0 {
            return Ok(None);
        }
        if fs::read_to_string(&self.path).map_err(|e| e.to_string())? != self.source {
            return Err("Save changed on disk. Reload it before applying.".into());
        }
        let backup = backup_path(&self.path)?;
        fs::copy(&self.path, &backup).map_err(|e| e.to_string())?;
        let tmp = sidecar(&self.path, "tmp")?;
        let write = (|| -> std::io::Result<()> {
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            f.write_all(result.as_bytes())?;
            f.sync_all()?;
            fs::set_permissions(&tmp, fs::metadata(&self.path)?.permissions())?;
            if fs::read_to_string(&self.path)? != self.source {
                return Err(std::io::Error::other("Save changed during write"));
            }
            fs::rename(&tmp, &self.path)?;
            Ok(())
        })();
        if let Err(e) = write {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Write failed: {e}; backup: {}", backup.display()));
        }
        Ok(Some((backup, count)))
    }
}
fn backup_path(path: &Path) -> Result<PathBuf> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = if parent
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("save"))
    {
        parent.parent().unwrap_or(parent).join("backups")
    } else {
        parent.join("backups")
    };
    fs::create_dir_all(&dir).map_err(|e| format!("Unable to create backup directory: {e}"))?;
    let name = sidecar(path, "bak")?;
    Ok(dir.join(name.file_name().ok_or("Missing backup filename")?))
}
fn sidecar(path: &Path, ext: &str) -> Result<PathBuf> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let name = path
        .file_name()
        .ok_or("Missing filename")?
        .to_string_lossy();
    Ok(path.with_file_name(format!("{name}.{ext}.{nanos}")))
}
struct Patch<'a> {
    source: &'a str,
    changes: BTreeMap<usize, (usize, i64)>,
}
impl Patch<'_> {
    fn set(&mut self, n: &Node, k: &str, v: i64) -> Result<()> {
        self.set_node(field(n, k)?, v)
    }
    fn set_node(&mut self, field: &Node, v: i64) -> Result<()> {
        let old = field.int(self.source).ok_or("Invalid integer field")?;
        if old != v {
            self.changes.insert(field.span.start, (field.span.end, v));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(name: &str) -> String {
        format!(
            r#"{{"player_name":"{name}","shirt_number":1,"position":7,"status_bucket":7,"injury":3,"cards":2,"passing":5,"velocity":6,"heading":7,"tackling":8,"control":9,"speed":10,"finishing":11,"price":12,"nationality":18,"form":-12,"goal_stats":[5,2,0,0],"other":99}}"#
        )
    }
    fn team(id: i64, name: &str, player_name: &str) -> String {
        format!(
            r#"{{"team":{{"global_team_number":{id},"team_name":"{name}"}},"players":[{}]}}"#,
            player(player_name)
        )
    }
    fn fixture() -> String {
        let home = team(1, "Home", "A");
        let away = team(2, "Away", "A");
        let reserve = player("B");
        format!(
            r#"{{"schema_version":3,"file_kind":"career","career_scalars":{{"new_balance":3000000,"old_balance":2900000,"season_transfer_quota":8,"other":42}},"career_team":{home},"current_team":{home},"career_team_reserves":[{reserve}],"current_team_reserves":[{reserve}],"selected_teams":[{away},{home}],"ffp":{{"on":1,"block":1,"fine":2000}},"extra":"preserve me"}}"#
        )
    }
    fn all() -> Cheats {
        let mut c = Cheats {
            balance: Some(100_000_000),
            heal: true,
            cards: true,
            transfers: Some(32),
            ffp: true,
            ..Default::default()
        };
        c.player_edits.insert(
            0,
            PlayerEdit {
                skills: [15; 7],
                price: 49,
            },
        );
        c
    }
    #[test]
    fn every_cheat_is_scoped_and_preserves_other_fields() {
        let s = Save::from_source("test.CAR".into(), fixture()).unwrap();
        let (out, count) = s.render(&all()).unwrap();
        assert!(count > 15);
        let n = Save::from_source("test.CAR".into(), out.clone()).unwrap();
        assert_eq!(n.balance, 100_000_000);
        assert_eq!(n.quota, 32);
        assert!(!n.ffp);
        assert!(n.players.iter().all(|p| !p.unavailable() && p.cards == 0));
        assert_eq!(n.players[0].skills, [15; 7]);
        assert_eq!(n.players[0].price, 49);
        assert_eq!(n.players[0].nationality, Some(18));
        assert_eq!(n.players[0].goals, Some([5, 2, 0, 0]));
        assert_eq!(n.players[0].form, Some(-12));
        assert_eq!(n.players[1].price, 12);
        assert!(out.contains(&team(2, "Away", "A")));
        assert!(out.contains(r#""other":42"#));
        assert!(out.contains(r#""fine":2000"#));
        assert!(out.contains(r#""old_balance":99900000"#));
        assert_eq!(n.render(&Cheats::default()).unwrap(), (out, 0));
    }
    #[test]
    fn ignores_stale_named_slots_even_when_patching() {
        let source = fixture().replace(
            r#""new_balance":3000000"#,
            r#""career_num_players":1,"new_balance":3000000"#,
        );
        let s = Save::from_source("test.CAR".into(), source).unwrap();
        assert_eq!(s.players.len(), 1);
        assert_eq!(s.ignored_slots, 1);
        let (out, _) = s.render(&all()).unwrap();
        assert!(out.contains(&player("B"))); // entire reserve record untouched
        let n = Save::from_source("test.CAR".into(), out).unwrap();
        assert_eq!(n.players.len(), 1);
        assert_eq!(n.ignored_slots, 1);
    }
    #[test]
    fn reset_form_and_status_are_independent() {
        let s = Save::from_source("test.CAR".into(), fixture()).unwrap();
        let mut c = Cheats::default();
        c.reset_form_players.insert(0);
        let (out, _) = s.render(&c).unwrap();
        let n = Save::from_source("test.CAR".into(), out.clone()).unwrap();
        assert_eq!(n.players[0].form, Some(0));
        assert_eq!(n.players[1].form, Some(-12));
        assert_eq!(n.players[0].status, 7);
        assert_eq!(n.players[0].injury, 3);
        assert_eq!(n.players[0].cards, 2);
        assert_eq!(n.players[0].price, 12);
        assert_eq!(n.players[0].goals, Some([5, 2, 0, 0]));
        assert!(out.contains(&team(2, "Away", "A")));
        c.reset_form_players.clear();
        c.recover_players.insert(0);
        let n = Save::from_source("test.CAR".into(), s.render(&c).unwrap().0).unwrap();
        assert_eq!(n.players[0].form, Some(-12));
        assert_eq!(n.players[0].injury, 0);
        assert_eq!(n.players[0].status, 0);
        assert_eq!(n.players[0].cards, 2);
        c.reset_form = true;
        let n = Save::from_source("test.CAR".into(), s.render(&c).unwrap().0).unwrap();
        assert!(n.players.iter().all(|p| p.form == Some(0)));
    }
    #[test]
    fn preserves_special_form_and_marks_dirty() {
        let source = fixture()
            .replace(r#""form":-12"#, r#""form":-101"#)
            .replace(
                r#""global_team_number":1"#,
                r#""global_team_number":1,"player_values_dirty":0"#,
            );
        let s = Save::from_source("test.CAR".into(), source).unwrap();
        let mut c = Cheats {
            reset_form: true,
            ..Default::default()
        };
        assert_eq!(s.render(&c).unwrap().1, 0);
        c.player_edits.insert(
            0,
            PlayerEdit {
                skills: s.players[0].skills,
                price: 20,
            },
        );
        let n = Save::from_source("test.CAR".into(), s.render(&c).unwrap().0).unwrap();
        assert_eq!(n.players[0].form, Some(-101));
        assert_eq!(n.players[0].price, 20);
        assert_eq!(
            int(
                n.root.get("career_team").unwrap().get("team").unwrap(),
                "player_values_dirty",
                &n.source
            )
            .unwrap(),
            1
        );
    }
    fn wage_fixture() -> String {
        let mut slots = vec!["1000", "1000"];
        slots.resize(32, "0");
        let extra = format!(
            r#""new_balance":3000000,"total_team_value":144000,"team_value_divisor":43,"wage_scaling_divisor":72,"weekly_player_wages":2000,"weekly_running_costs":5000,"career_num_players":2,"is_national_team":0,"weekly_wage_by_player_index":[{}],"current_match_players":[1,0]"#,
            slots.join(",")
        );
        fixture()
            .replace(r#""new_balance":3000000"#, &extra)
            .replace(
                r#""extra":"preserve me""#,
                r#""extra":"preserve me","squad_extras":{"left":[]},"b_team":{"called":[]}"#,
            )
    }
    #[test]
    fn wage_repair_and_automatic_price_edit() {
        let s = Save::from_source("test.CAR".into(), wage_fixture()).unwrap();
        let c = Cheats {
            recalculate_wages: true,
            ..Default::default()
        };
        let plan = s.wage_plan(&c).unwrap();
        // price 12, form -12: displayed band 24, 140K, stock wage 242.
        assert_eq!(plan.changes, vec![(0, 242), (1, 242)]);
        assert_eq!(plan.projection.wages, 484);
        let n = Save::from_source("test.CAR".into(), s.render(&c).unwrap().0).unwrap();
        assert_eq!(n.finance.unwrap().weekly_wages, 484);
        assert_eq!(n.finance.unwrap().total, 34848);
        assert_eq!(n.balance, s.balance);
        assert_eq!(n.ffp, s.ffp);
        assert_eq!(n.render(&c).unwrap().1, 0);
        let mut edit = Cheats::default();
        edit.player_edits.insert(
            1,
            PlayerEdit {
                skills: s.players[1].skills,
                price: 28,
            },
        );
        let after = Save::from_source("test.CAR".into(), s.render(&edit).unwrap().0).unwrap();
        assert_eq!(after.players[0].weekly_wage, Some(1000));
        assert_ne!(after.players[1].weekly_wage, Some(1000));
        assert_eq!(
            after.finance.unwrap().weekly_wages,
            after.players.iter().map(|p| p.weekly_wage.unwrap()).sum()
        );
        let invalid =
            Save::from_source("test.CAR".into(), wage_fixture().replace("[1,0]", "[0,0]")).unwrap();
        assert!(invalid.render(&c).is_err());
    }
    #[test]
    fn real_wage_repair_if_provided() {
        let Some(path) = std::env::var_os("SWOS_WAGE_TEST_SAVE") else {
            return;
        };
        let s = Save::open(Path::new(&path)).unwrap();
        let c = Cheats {
            recalculate_wages: true,
            ..Default::default()
        };
        let plan = s.wage_plan(&c).unwrap();
        println!(
            "{}: wages {} -> {}; annual {}; running {} -> {}; skipped {}",
            s.club,
            s.finance.unwrap().weekly_wages,
            plan.projection.wages,
            plan.projection.team_value,
            s.finance.unwrap().weekly_running,
            plan.projection.running,
            plan.skipped
        );
        let (out, _) = s.render(&c).unwrap();
        let n = Save::from_source("test.CAR".into(), out).unwrap();
        assert_eq!(n.finance.unwrap().weekly_wages, plan.projection.wages);
        assert_eq!(n.finance.unwrap().total, plan.projection.team_value);
        assert_eq!(n.finance.unwrap().weekly_running, plan.projection.running);
        assert_eq!(n.balance, s.balance);
        assert_eq!(n.render(&c).unwrap().1, 0);
        for (a, b) in s.players.iter().zip(&n.players) {
            assert_eq!(a.price, b.price);
            assert_eq!(a.skills, b.skills);
            assert_eq!(a.form, b.form);
        }
    }
    #[test]
    fn financial_repair_and_budget_regression() {
        let source=fixture().replace(r#""new_balance":3000000"#,r#""new_balance":3000000,"total_team_value":22502088,"team_value_divisor":43,"wage_scaling_divisor":72,"weekly_player_wages":312529,"weekly_running_costs":1010000"#);
        let s = Save::from_source("test.CAR".into(), source).unwrap();
        let (output, count) = s.render(&Cheats::default()).unwrap();
        assert_eq!(count, 1);
        let after = Save::from_source("test.CAR".into(), output).unwrap();
        assert_eq!(after.finance.unwrap().divisor, 56);
        assert_eq!(after.balance, s.balance);
        let mut c = Cheats {
            weekly_cost_limit: Some(1000),
            ..Default::default()
        };
        let n = crate::boost::individual(
            s.players[0].position,
            &PlayerEdit {
                skills: s.players[0].skills,
                price: s.players[0].price,
            },
        )
        .unwrap();
        let limited = s.limit_boost(n, 0, &c);
        assert_eq!(limited.price, s.players[0].price);
        assert_ne!(limited.skills, s.players[0].skills);
        c.player_edits.insert(
            0,
            PlayerEdit {
                skills: s.players[0].skills,
                price: 48,
            },
        );
        assert!(s.render(&c).is_err());
    }
    #[test]
    fn shirt_change_only_and_duplicate_protection() {
        let s = Save::from_source("test.CAR".into(), fixture()).unwrap();
        let mut c = Cheats::default();
        c.shirt_edits.insert(0, 23);
        let (out, count) = s.render(&c).unwrap();
        assert_eq!(count, 3); // career, current, same-club selected mirror
        let n = Save::from_source("test.CAR".into(), out.clone()).unwrap();
        assert_eq!(n.players[0].shirt, 23);
        assert_eq!(n.players[1].shirt, 1);
        assert_eq!(n.players[0].skills, s.players[0].skills);
        assert!(out.contains(&team(2, "Away", "A")));
        c.shirt_edits.insert(1, 23);
        assert!(s.render(&c).is_err());
        c.shirt_edits.insert(1, 100);
        assert!(s.render(&c).is_err());
        c.shirt_edits.insert(1, 2);
        assert!(s.render(&c).is_ok());
    }
    #[test]
    fn backups_and_stale_save_protection() {
        let root = std::env::temp_dir().join(format!(
            "swos-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let p = root.join("TEST.CAR");
        let original = fixture();
        fs::write(&p, &original).unwrap();
        let s = Save::open(&p).unwrap();
        let (backup, _) = s.apply(&all()).unwrap().unwrap();
        assert!(backup.starts_with(root.join("backups")));
        assert_eq!(fs::read_to_string(backup).unwrap(), original);
        assert!(s.apply(&all()).is_err());
        let n = Save::open(&p).unwrap();
        assert!(n
            .render(&Cheats {
                balance: Some(101_000_000),
                ..Default::default()
            })
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn backup_outside_save_directory_and_individual_recovery() {
        let root = std::env::temp_dir().join(format!(
            "swos-backup-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let save_dir = root.join("save");
        fs::create_dir_all(&save_dir).unwrap();
        let path = save_dir.join("TEST.CAR");
        let original = fixture().replace("\"injury\":3", "\"injury\":0");
        fs::write(&path, &original).unwrap();
        let s = Save::open(&path).unwrap();
        let mut c = Cheats::default();
        c.recover_players.insert(0);
        let (backup, _) = s.apply(&c).unwrap().unwrap();
        assert!(backup.starts_with(root.join("backups")));
        assert_eq!(fs::read_to_string(backup).unwrap(), original);
        let n = Save::open(&path).unwrap();
        assert!(!n.players[0].unavailable());
        assert!(n.players[1].unavailable());
        assert_eq!(n.players[0].cards, 2);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn keeper_price_only() {
        let original = fixture().replace("\"position\":7", "\"position\":0");
        let s = Save::from_source("test.CAR".into(), original).unwrap();
        let mut c = Cheats::default();
        c.player_edits.insert(
            0,
            PlayerEdit {
                skills: [15; 7],
                price: 40,
            },
        );
        let (out, _) = s.render(&c).unwrap();
        let n = Save::from_source("test.CAR".into(), out).unwrap();
        assert_eq!(n.players[0].skills, s.players[0].skills);
        assert_eq!(n.players[0].price, 40);
        assert_eq!(n.players[1].price, 12);
    }
    #[test]
    fn real_save_boost_if_provided() {
        let Some(path) = std::env::var_os("SWOS_TEST_SAVE") else {
            return;
        };
        let source = fs::read_to_string(&path).unwrap();
        let s = Save::from_source(PathBuf::from(path), source.clone()).unwrap();
        let cases = std::iter::once((None, None)).chain(
            s.boost_benchmarks
                .leagues
                .iter()
                .map(|(n, l)| (Some(*n), Some(l))),
        );
        for (code, league) in cases {
            let plan =
                crate::boost::plan(&s.players, league, crate::boost::Level::Balanced).unwrap();
            let cheats = Cheats {
                player_edits: plan.edits.clone(),
                ..Default::default()
            };
            let (output, count) = s.render(&cheats).unwrap();
            let after = Save::from_source("preview.CAR".into(), output).unwrap();
            assert_eq!(after.balance, s.balance);
            assert_eq!(after.quota, s.quota);
            assert_eq!(after.players.len(), s.players.len());
            for (before, after) in s.players.iter().zip(&after.players) {
                assert_eq!(before.name, after.name);
                assert_eq!(before.position, after.position);
                assert_eq!(before.injury, after.injury);
                assert!(after.price >= before.price);
                assert!(after.skills.iter().zip(before.skills).all(|(a, b)| *a >= b));
                if before.position == 0 {
                    assert_eq!(after.skills, before.skills);
                    assert!(after.price <= 40 || after.price == before.price);
                }
            }
            println!("Boost {:?}: {} peers, {} players, {count} fields, value {} -> {}, skills {:.2} -> {:.2}",code,plan.peer_teams,plan.edits.len(),plan.value_before,plan.value_after,plan.skills_before,plan.skills_after);
        }
        assert_eq!(fs::read_to_string(&s.path).unwrap(), source);
    }

    #[test]
    fn real_save_form_reset_if_provided() {
        let Some(path) = std::env::var_os("SWOS_TEST_SAVE") else {
            return;
        };
        let s = Save::open(Path::new(&path)).unwrap();
        let Some(i) = s
            .players
            .iter()
            .position(|p| players::form_can_reset(p.form, p.flags) && p.form != Some(0))
        else {
            return;
        };
        let mut c = Cheats::default();
        c.reset_form_players.insert(i);
        let (out, _) = s.render(&c).unwrap();
        let n = Save::from_source("preview.CAR".into(), out).unwrap();
        for (j, (a, b)) in s.players.iter().zip(&n.players).enumerate() {
            assert_eq!(b.form, if i == j { Some(0) } else { a.form });
            assert_eq!(a.skills, b.skills);
            assert_eq!(a.price, b.price);
            assert_eq!(a.status, b.status);
            assert_eq!(a.injury, b.injury);
            assert_eq!(a.cards, b.cards);
            assert_eq!(a.goals, b.goals);
        }
        c.reset_form = true;
        let n = Save::from_source("preview.CAR".into(), s.render(&c).unwrap().0).unwrap();
        assert!(n
            .players
            .iter()
            .zip(&s.players)
            .all(|(after, before)| after.form
                == if players::form_can_reset(before.form, before.flags) {
                    Some(0)
                } else {
                    before.form
                }));
        // Array of undocumented modifiers is byte-for-byte unchanged.
        let read_modifiers = |save: &Save| {
            save.root
                .get("career_scalars")
                .and_then(|v| v.get("player_form_modifiers"))
                .map(|n| save.source[n.span.clone()].to_owned())
        };
        assert_eq!(read_modifiers(&s), read_modifiers(&n));
    }
    #[test]
    fn real_save_individual_boost_if_provided() {
        let Some(path) = std::env::var_os("SWOS_TEST_SAVE") else {
            return;
        };
        let s = Save::open(Path::new(&path)).unwrap();
        let (i, edit) = s
            .players
            .iter()
            .enumerate()
            .find_map(|(i, p)| {
                crate::boost::individual(
                    p.position,
                    &PlayerEdit {
                        skills: p.skills,
                        price: p.price,
                    },
                )
                .map(|e| (i, e))
            })
            .unwrap();
        let mut c = Cheats::default();
        c.player_edits.insert(i, edit.clone());
        let (out, _) = s.render(&c).unwrap();
        let after = Save::from_source("preview.CAR".into(), out).unwrap();
        for (j, (a, b)) in s.players.iter().zip(&after.players).enumerate() {
            assert_eq!(a.name, b.name);
            assert_eq!(a.nationality, b.nationality);
            assert_eq!(a.goals, b.goals);
            assert_eq!(a.form, b.form);
            assert_eq!(a.injury, b.injury);
            if i == j {
                assert_eq!(b.skills, edit.skills);
                assert_eq!(b.price, edit.price);
            } else {
                assert_eq!(a.skills, b.skills);
                assert_eq!(a.price, b.price);
            }
        }
    }
    #[test]
    fn real_save_copy_if_provided() {
        let Some(path) = std::env::var_os("SWOS_TEST_SAVE") else {
            return;
        };
        let original = fs::read_to_string(path).unwrap();
        let root = std::env::temp_dir().join(format!(
            "swos-real-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let p = root.join("COPY.CAR");
        fs::write(&p, &original).unwrap();
        let s = Save::open(&p).unwrap();
        println!("Testing {} with {} players", s.club, s.players.len());
        let mut c = all();
        c.player_edits.clear();
        let i = s.players.iter().position(|p| p.position != 0).unwrap();
        c.player_edits.insert(
            i,
            PlayerEdit {
                skills: [15; 7],
                price: 49,
            },
        );
        let haaland = s.players.iter().find(|p| p.name == "ERLING HAALAND");
        if let Some(p) = haaland {
            println!("Haaland before: injury {}, status {}", p.injury, p.status);
        }
        let (b, count) = s.apply(&c).unwrap().unwrap();
        assert_eq!(fs::read_to_string(b).unwrap(), original);
        let n = Save::open(&p).unwrap();
        assert_eq!(n.balance, 100_000_000);
        assert_eq!(n.quota, 32);
        assert!(!n.ffp);
        assert_eq!(n.players[i].skills, [15; 7]);
        assert_eq!(n.players[i].price, 49);
        if let Some(p) = n.players.iter().find(|p| p.name == "ERLING HAALAND") {
            assert!(!p.unavailable());
            println!("Haaland after: injury {}, status {}", p.injury, p.status);
        }
        assert!(n.players.iter().all(|p| !p.unavailable() && p.cards == 0));
        println!("Verified {count} changed integer fields");
        fs::remove_dir_all(root).unwrap();
    }
}
