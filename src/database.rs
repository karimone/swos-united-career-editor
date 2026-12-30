// Optional, locally imported official season reference. No database is bundled.
use crate::{
    players,
    save::{Player, PlayerEdit},
};
use calamine::{open_workbook, Data, Reader, Xlsx};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

pub const URL: &str = "https://swosunited.com/world26-27/swos-database-2627.xlsx";
pub const FILENAME: &str = "swos-database-2627.xlsx";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Original {
    pub name: String,
    pub nationality: String,
    pub position: i64,
    pub club: String,
    pub league: String,
    pub value: i64,
    pub price: i64,
    pub skills: [i64; 7],
}
#[derive(Default)]
pub struct Database {
    entries: HashMap<String, Vec<Original>>,
    pub count: usize,
}
#[derive(Clone, Copy)]
pub enum Match<'a> {
    Found(&'a Original),
    Missing,
    Ambiguous,
}
impl Match<'_> {
    pub fn label(self) -> &'static str {
        match self {
            Self::Found(_) => "Matched",
            Self::Missing => "No exact match",
            Self::Ambiguous => "Ambiguous",
        }
    }
}
fn key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}
fn role(s: &str) -> Option<i64> {
    Some(match s {
        "G" | "GK" => 0,
        "RB" => 1,
        "LB" => 2,
        "D" => 3,
        "RW" => 4,
        "LW" => 5,
        "M" => 6,
        "A" => 7,
        _ => return None,
    })
}
fn cell_text(cell: Option<&Data>) -> Option<&str> {
    match cell? {
        Data::String(s) => Some(s.trim()),
        _ => None,
    }
}
fn cell_int(cell: Option<&Data>) -> Option<i64> {
    match cell? {
        Data::Int(v) => Some(*v),
        Data::Float(v) if v.is_finite() && v.fract() == 0.0 => Some(*v as i64),
        _ => None,
    }
}
fn price_for_value(value: i64, cap: i64) -> Option<i64> {
    (1..=cap)
        .rev()
        .find(|&code| players::PRICES[code as usize] <= value)
}
impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
            return Err("Reference workbook exceeds 32 MiB".into());
        }
        let mut workbook: Xlsx<_> =
            open_workbook(path).map_err(|e: calamine::XlsxError| e.to_string())?;
        let range = workbook
            .worksheet_range("players")
            .map_err(|e| e.to_string())?;
        let mut rows = range.rows();
        let header = rows
            .find(|r| cell_text(r.get(1)) == Some("name") && cell_text(r.get(3)) == Some("pos"))
            .ok_or("Missing players header")?;
        let required = [
            (1, "name"),
            (3, "pos"),
            (4, "nat"),
            (5, "PA"),
            (6, "VE"),
            (7, "HE"),
            (8, "TA"),
            (9, "CO"),
            (10, "SP"),
            (11, "FI"),
            (12, "GK"),
            (14, "value"),
            (16, "team"),
            (17, "league"),
            (18, "type"),
        ];
        if required
            .iter()
            .any(|(i, h)| cell_text(header.get(*i)) != Some(*h))
        {
            return Err("Unsupported reference workbook layout".into());
        }
        let mut db = Self::default();
        for row in rows {
            // Club rows are canonical. National entries duplicate some club players.
            if cell_text(row.get(18)) != Some("CLUB") {
                continue;
            }
            let parse = || -> Option<Original> {
                let name = cell_text(row.get(1))?;
                let nationality = cell_text(row.get(4))?;
                let position = role(cell_text(row.get(3))?)?;
                let value = cell_int(row.get(14))?;
                let mut skills = [0; 7];
                for (i, v) in skills.iter_mut().enumerate() {
                    *v = cell_int(row.get(5 + i))?;
                    if !(0..=7).contains(v) {
                        return None;
                    }
                }
                let price = if position == 0 {
                    // The GK column is the underlying ability/price code.
                    let code = cell_int(row.get(12))?;
                    if !(0..=40).contains(&code)
                        || players::actual_value(code, Some(0), 0)? != value
                    {
                        return None;
                    }
                    code
                } else {
                    let code = price_for_value(value, 48)?;
                    if players::PRICES[code as usize] != value {
                        return None;
                    }
                    code
                };
                if name.is_empty() || nationality.is_empty() {
                    return None;
                }
                Some(Original {
                    name: name.into(),
                    nationality: nationality.into(),
                    position,
                    club: cell_text(row.get(16))?.into(),
                    league: cell_text(row.get(17))?.into(),
                    value,
                    price,
                    skills,
                })
            };
            if let Some(o) = parse() {
                let bucket = db.entries.entry(key(&o.name)).or_default();
                if !bucket.contains(&o) {
                    bucket.push(o);
                    db.count += 1;
                }
            }
        }
        if db.count == 0 {
            return Err("No valid club players in reference workbook".into());
        }
        Ok(db)
    }
    pub fn find(&self, p: &Player) -> Match<'_> {
        let nat = players::nationality(p.nationality);
        let Some(bucket) = self.entries.get(&key(&p.name)) else {
            return Match::Missing;
        };
        let mut candidates = bucket
            .iter()
            .filter(|o| o.position == p.position && nat.split('/').any(|n| n == o.nationality));
        match (candidates.next(), candidates.next()) {
            (Some(o), None) => Match::Found(o),
            (Some(_), Some(_)) => Match::Ambiguous,
            _ => Match::Missing,
        }
    }
    // Restore selected fields to the original reference in either direction.
    pub fn restore(
        &self,
        player: &Player,
        current: &PlayerEdit,
        prices: bool,
        skills: bool,
    ) -> Option<PlayerEdit> {
        let Match::Found(o) = self.find(player) else {
            return None;
        };
        if players::special_status(player.form, player.flags).is_some() {
            return None;
        }
        let mut edit = current.clone();
        if prices {
            edit.price = o.price;
        }
        if skills && player.position != 0 {
            for (v, original) in edit.skills.iter_mut().zip(o.skills) {
                *v = (*v & 8) | original;
            }
        }
        Some(edit)
    }
    pub fn restore_plan(
        &self,
        players: &[Player],
        prices: bool,
        skills: bool,
    ) -> BTreeMap<usize, PlayerEdit> {
        players
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let current = PlayerEdit {
                    price: p.price,
                    skills: p.skills,
                };
                let edit = self.restore(p, &current, prices, skills)?;
                (edit.price != current.price || edit.skills != current.skills).then_some((i, edit))
            })
            .collect()
    }
    pub fn clubs(&self) -> Vec<(String, String)> {
        let mut clubs: Vec<_> = self
            .entries
            .values()
            .flatten()
            .map(|o| (o.league.clone(), o.club.clone()))
            .collect();
        clubs.sort_unstable();
        clubs.dedup();
        clubs
    }
    pub fn club_league(&self, club: &str) -> Option<String> {
        let k = key(club);
        let mut leagues: Vec<_> = self
            .entries
            .values()
            .flatten()
            .filter(|o| key(&o.club) == k)
            .map(|o| o.league.clone())
            .collect();
        leagues.sort_unstable();
        leagues.dedup();
        (leagues.len() == 1).then(|| leagues.remove(0))
    }
    pub fn club_benchmark(&self, league: &str, club: &str) -> crate::boost::League {
        let k = key(club);
        let team: Vec<_> = self
            .entries
            .values()
            .flatten()
            .filter(|o| o.league == league && key(&o.club) == k)
            .map(|o| crate::boost::Peer {
                position: o.position,
                skills: o.skills,
                price: o.price,
            })
            .collect();
        crate::boost::League {
            teams: if team.len() >= 11 { vec![team] } else { vec![] },
        }
    }
    pub fn division_benchmark(
        &self,
        club_names: &[String],
        own_club: &str,
    ) -> crate::boost::League {
        let country = self.club_league(own_club);
        let clubs = self.clubs();
        let mut seen = std::collections::BTreeSet::new();
        let mut teams = Vec::new();
        for name in club_names {
            let target = key(name);
            let candidates: Vec<_> = clubs
                .iter()
                .filter(|(league, club)| {
                    key(club) == target && country.as_ref().is_none_or(|c| c == league)
                })
                .collect();
            if candidates.len() != 1 {
                continue;
            }
            let (league, club) = candidates[0];
            if !seen.insert((league, club)) {
                continue;
            }
            teams.extend(self.club_benchmark(league, club).teams);
        }
        crate::boost::League { teams }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player() -> Player {
        Player {
            name: " Example  Player ".into(),
            shirt: 10,
            reserve: false,
            injury: 0,
            status: 0,
            position: 7,
            cards: 0,
            skills: [15; 7],
            price: 48,
            nationality: Some(18),
            form: Some(0),
            flags: 0,
            weekly_wage: None,
            goals: None,
        }
    }
    fn db() -> Database {
        let o = Original {
            name: "EXAMPLE PLAYER".into(),
            nationality: "ITA".into(),
            position: 7,
            club: "EXAMPLE".into(),
            league: "ITALY".into(),
            value: 50_000,
            price: 4,
            skills: [2; 7],
        };
        Database {
            entries: HashMap::from([(key(&o.name), vec![o])]),
            count: 1,
        }
    }
    #[test]
    fn exact_match_and_conservative_reduction() {
        let db = db();
        let mut p = player();
        let current = PlayerEdit {
            price: p.price,
            skills: p.skills,
        };
        assert!(matches!(db.find(&p), Match::Found(_)));
        let e = db.restore(&p, &current, true, false).unwrap();
        assert_eq!(e.price, 4);
        assert_eq!(e.skills, [15; 7]);
        let e = db.restore(&p, &current, true, true).unwrap();
        assert_eq!(e.price, 4);
        assert_eq!(e.skills, [10; 7]);
        let low = PlayerEdit {
            price: 1,
            skills: [8; 7],
        };
        let restored = db.restore(&p, &low, true, true).unwrap();
        assert_eq!(restored.price, 4);
        assert_eq!(restored.skills, [10; 7]);
        p.form = Some(-101);
        assert!(db.restore(&p, &current, true, true).is_none());
        p.nationality = Some(70);
        assert!(matches!(db.find(&p), Match::Missing));
    }
    #[test]
    fn real_database_team_benchmark_if_provided() {
        let (Some(db_path), Some(save_path)) = (
            std::env::var_os("SWOS_TEST_DB"),
            std::env::var_os("SWOS_TEST_SAVE"),
        ) else {
            return;
        };
        let db = Database::open(Path::new(&db_path)).unwrap();
        let save = crate::save::Save::open(Path::new(&save_path)).unwrap();
        let mut c = crate::save::Cheats {
            player_edits: db.restore_plan(&save.players, true, true),
            ..Default::default()
        };
        let effective = save.effective_players(&c);
        let restore_again = db.restore_plan(&effective, true, true);
        assert!(restore_again.is_empty(), "Restore should be idempotent");
        let mut benchmarks: Vec<_> = save
            .boost_benchmarks
            .club_names
            .iter()
            .map(|(code, names)| (*code, db.division_benchmark(names, &save.club)))
            .filter(|(_, l)| l.teams.len() >= 3)
            .collect();
        benchmarks.sort_by_key(|(code, _)| *code);
        if save.club == "SALUZZO" {
            assert!(!benchmarks.is_empty());
        }
        if let Some((code, league)) = benchmarks.first() {
            let mut plan = crate::boost::plan_with_options(
                &effective,
                Some(league),
                crate::boost::Level::Balanced,
                false,
                false,
            )
            .unwrap();
            println!(
                "Division {code}: {} official clubs, {} boosted players (after queued restore)",
                league.teams.len(),
                plan.edits.len()
            );
            assert!(plan
                .edits
                .iter()
                .all(|(i, e)| effective[*i].position == 0 || e.price == effective[*i].price));
            save.limit_team_boost(&mut plan, &c);
            c.player_edits.extend(plan.edits);
            let (rendered, _) = save.render(&c).unwrap();
            let result = crate::save::Save::from_source("test.CAR".into(), rendered).unwrap();
            assert_eq!(result.players.len(), save.players.len());
        }
    }
    #[test]
    fn duplicate_is_not_guessed() {
        let mut db = db();
        let records = db.entries.get_mut("EXAMPLE PLAYER").unwrap();
        let mut o = records[0].clone();
        o.club = "OTHER".into();
        records.push(o);
        assert!(matches!(db.find(&player()), Match::Ambiguous));
        assert!(db.restore_plan(&[player()], true, true).is_empty());
    }
}
