use crate::json::{self, Node, Result};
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
}
#[derive(Default, Clone)]
pub struct Cheats {
    pub balance: Option<i64>,
    pub heal: bool,
    pub cards: bool,
    pub transfers: Option<i64>,
    pub ffp: bool,
    pub player_edits: BTreeMap<usize, PlayerEdit>,
    pub recover_players: std::collections::BTreeSet<usize>,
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
fn player_nodes(root: &Node) -> Result<Vec<(&Node, bool)>> {
    let p = team_players(field(root, "career_team")?)?;
    let reserves = arr(root, "career_team_reserves")?;
    let mut out: Vec<_> = p.iter().map(|p| (p, false)).collect();
    out.extend(reserves.iter().map(|p| (p, true)));
    Ok(out)
}
fn active(n: &Node) -> bool {
    n.get("player_name")
        .and_then(Node::text)
        .is_some_and(|v| !v.trim().is_empty() && !v.starts_with("*ERR*"))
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
        for (n, reserve) in player_nodes(&root)?.into_iter().filter(|(n, _)| active(n)) {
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
            });
        }
        if players.is_empty() {
            return Err("No career players".into());
        }
        Ok(Self {
            path,
            source,
            root,
            club,
            balance,
            quota,
            ffp,
            players,
        })
    }
    pub fn render(&self, c: &Cheats) -> Result<(String, usize)> {
        let mut p = Patch {
            source: &self.source,
            changes: BTreeMap::new(),
        };
        let scalars = field(&self.root, "career_scalars")?;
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
        // Only career players are canonical. Update same-club mirrors only for unique name matches.
        let canonical: Vec<_> = player_nodes(&self.root)?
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
        for (i, node) in canonical.iter().enumerate() {
            let name = &self.players[i].name;
            let unique = self.players.iter().filter(|x| x.name == *name).count() == 1;
            let copies = std::iter::once(*node).chain(mirrors.iter().copied().filter(|n| {
                unique && n.get("player_name").and_then(Node::text) == Some(name.as_str())
            }));
            for n in copies {
                if c.heal || c.recover_players.contains(&i) {
                    p.set(n, "injury", 0)?;
                    p.set(n, "status_bucket", 0)?;
                }
                if c.cards {
                    p.set(n, "cards", 0)?;
                }
                if let Some(e) = c.player_edits.get(&i) {
                    if self.players[i].position != 0 {
                        for (k, v) in SKILLS.iter().zip(e.skills) {
                            if !(0..=15).contains(&v) {
                                return Err("Skill must be 0–15".into());
                            }
                            p.set(n, k, v)?;
                        }
                    }
                    if !(0..=49).contains(&e.price) {
                        return Err("Price code must be 0–49".into());
                    }
                    p.set(n, "price", e.price)?;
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
        let field = field(n, k)?;
        let old = field
            .int(self.source)
            .ok_or_else(|| format!("Invalid integer: {k}"))?;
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
            r#"{{"player_name":"{name}","shirt_number":1,"position":7,"status_bucket":7,"injury":3,"cards":2,"passing":5,"velocity":6,"heading":7,"tackling":8,"control":9,"speed":10,"finishing":11,"price":12,"other":99}}"#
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
        assert_eq!(n.players[1].price, 12);
        assert!(out.contains(&team(2, "Away", "A")));
        assert!(out.contains(r#""other":42"#));
        assert!(out.contains(r#""fine":2000"#));
        assert!(out.contains(r#""old_balance":99900000"#));
        assert_eq!(n.render(&Cheats::default()).unwrap(), (out, 0));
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
