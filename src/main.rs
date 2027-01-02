mod boost;
mod database;
mod database_cache;
mod finance;
mod json;
mod players;
mod save;
use eframe::egui::{self, Color32, RichText};
use save::{Cheats, PlayerEdit, Save, SKILLS};
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTHOR: &str = "Karim Norman Gorjux";
const EMAIL: &str = "karim@gorjux.net";

fn save_folders() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        for name in ["SWOSU", "SWOS"] {
            dirs.push(
                PathBuf::from(&home)
                    .join("Library/Application Support")
                    .join(name)
                    .join("save"),
            );
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::var_os("HOME") {
        for name in [".swosu", ".swos"] {
            dirs.push(PathBuf::from(&home).join(name).join("save"));
        }
        for name in ["SWOSU", "SWOS"] {
            dirs.push(
                PathBuf::from(&home)
                    .join(".local/share")
                    .join(name)
                    .join("save"),
            );
        }
    }
    #[cfg(target_os = "windows")]
    for key in ["USERPROFILE", "APPDATA", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(key) {
            let base = if key == "USERPROFILE" {
                PathBuf::from(base).join("Documents")
            } else {
                PathBuf::from(base)
            };
            for name in ["SWOSU", "SWOS"] {
                dirs.push(base.join(name).join("save"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("save"));
        dirs.push(cwd);
    }
    dirs
}

fn main() -> eframe::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--version" || a == "-V") {
        println!("SWOS United Career Editor v{VERSION} — {AUTHOR} <{EMAIL}>");
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--inspect") {
        match args
            .get(1)
            .ok_or("Usage: swos-career-editor --inspect FILE.CAR".to_owned())
            .and_then(|p| Save::open(Path::new(p)))
        {
            Ok(s) => {
                println!(
                    "{} | balance: {} | transfer quota: {} | FFP: {} | players: {}",
                    s.club,
                    s.balance,
                    s.quota,
                    s.ffp,
                    s.players.len()
                );
                if let Some(f) = s.finance {
                    println!(
                        "Weekly wages: €{} | Running: €{} | Total: €{} | Gate divisor: {}",
                        f.weekly_wages,
                        f.weekly_running,
                        f.weekly_cost(),
                        f.divisor
                    );
                    if let Some(p) = s.projection(&Cheats::default()) {
                        println!(
                            "Conservative forecast: wages €{} | running €{} | total €{}",
                            p.wages,
                            p.running,
                            p.total()
                        );
                    }
                    println!(
                        "Worst gate quotient: {:?} / 65535; required divisor: {:?}",
                        f.worst_gate(f.total),
                        s.safe_divisor(&Cheats::default())
                    );
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--recalculate-wages") {
        let result = (|| -> Result<(), String> {
            let path = args
                .get(1)
                .ok_or("Usage: --recalculate-wages FILE.CAR [--apply]")?;
            if args.len() > 3 || args.get(2).is_some_and(|a| a != "--apply") {
                return Err("Usage: --recalculate-wages FILE.CAR [--apply]".into());
            }
            let s = Save::open(Path::new(path))?;
            let c = Cheats {
                recalculate_wages: true,
                ..Default::default()
            };
            let p = s.wage_plan(&c)?;
            let f = s.finance.unwrap();
            println!(
                "{}: weekly wages {} -> {}; seasonal {} -> {}; running {} -> {}; {} skipped",
                s.club,
                f.weekly_wages,
                p.projection.wages,
                f.weekly_wages * f.wage_divisor,
                p.projection.wages * f.wage_divisor,
                f.weekly_running,
                p.projection.running,
                p.skipped
            );
            if args.get(2).is_some() {
                match s.apply(&c)? {
                    Some((backup, count)) => {
                        println!("Saved {count} fields; backup {}", backup.display())
                    }
                    None => println!("Already aligned"),
                }
            } else {
                println!("Preview only; use --apply to save with backup.");
            }
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--reference") {
        let result = (|| -> Result<(), String> {
            let save = Save::open(Path::new(
                args.get(1)
                    .ok_or("Usage: --reference FILE.CAR DATABASE.xlsx")?,
            ))?;
            let db = database::Database::open(Path::new(
                args.get(2)
                    .ok_or("Usage: --reference FILE.CAR DATABASE.xlsx")?,
            ))?;
            println!("{}: {} club entries in reference", save.club, db.count);
            let mut matched = 0;
            for p in &save.players {
                match db.find(p) {
                    database::Match::Found(o) => {
                        matched += 1;
                        println!(
                            "{} | {} -> original €{} | {} | skills {} -> {}",
                            p.name,
                            players::price(p.price),
                            o.value,
                            o.club,
                            players::skill_total(&p.skills),
                            o.skills.iter().sum::<i64>()
                        );
                    }
                    m => println!("{} | {}", p.name, m.label()),
                }
            }
            let c = Cheats {
                player_edits: db.restore_plan(&save.players, true, false),
                ..Default::default()
            };
            println!(
                "Matched {matched}/{}; {} price changes queued in preview",
                save.players.len(),
                c.player_edits.len()
            );
            if let (Some(before), Some(after)) =
                (save.projection(&Cheats::default()), save.projection(&c))
            {
                println!(
                    "Weekly estimated wages: {} -> {}; total: {} -> {}",
                    before.wages,
                    after.wages,
                    before.total(),
                    after.total()
                );
            }
            let (rendered, changes) = save.render(&c)?;
            let _ = Save::from_source(save.path.clone(), rendered)?;
            println!(
                "Validated {} changed fields (memory only, no save written)",
                changes
            );
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--cache-reference") {
        let action = if args.get(1).is_some_and(|a| a == "--refresh") {
            database_cache::Action::Refresh
        } else {
            database_cache::Action::Auto
        };
        match database_cache::load(action) {
            Ok(loaded) => println!(
                "{}: {} club records | {}",
                loaded.source,
                loaded.database.count,
                loaded.path.display()
            ),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut app = App::default();
    app.database_path = default_database_path();
    app.restore_prices = true;
    if let Some(p) = args.first() {
        app.path = p.clone();
        app.load();
    }
    eframe::run_native(
        &format!("SWOS United Career Editor v{VERSION}"),
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1450.0, 880.0])
                .with_min_inner_size([980.0, 650.0])
                .with_icon(
                    eframe::icon_data::from_png_bytes(include_bytes!("../assets/window-icon.png"))
                        .expect("valid embedded icon"),
                ),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = egui::Visuals::dark();
            style.visuals.panel_fill = Color32::from_rgb(19, 25, 32);
            style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 48, 56);
            style.visuals.selection.bg_fill = Color32::from_rgb(40, 115, 78);
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(211, 222, 230);
            style.visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(234, 239, 244);
            cc.egui_ctx.set_style(style);
            app.database_status =
                "Loading cached player reference or downloading it from SWOS United…".into();
            app.database_task = Some(start_database_job(
                cc.egui_ctx.clone(),
                database_cache::Action::Auto,
            ));
            Box::new(app)
        }),
    )
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Squad,
    Team,
    Finances,
    Database,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum BoostSource {
    #[default]
    DatabaseDivision,
    DatabaseClub,
    Career,
    Relative,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SquadFilter {
    #[default]
    All,
    Main,
    Reserves,
    Recovery,
    Edited,
}
#[derive(Default)]
struct App {
    path: String,
    save: Option<Save>,
    cheats: Cheats,
    balance_m: i64,
    quota: i64,
    money_enabled: bool,
    quota_enabled: bool,
    player: usize,
    player_editor_open: bool,
    message: String,
    error: bool,
    confirm: bool,
    boost_level: boost::Level,
    boost_league: Option<i64>,
    boost_preview: Option<boost::Plan>,
    database_path: String,
    database: Option<database::Database>,
    database_task: Option<std::sync::mpsc::Receiver<Result<database_cache::Loaded, String>>>,
    database_status: String,
    database_error: bool,
    cached_database_path: Option<PathBuf>,
    tab: Tab,
    boost_source: BoostSource,
    boost_prices: bool,
    reference_club: Option<(String, String)>,
    reference_filter: String,
    database_clubs: Vec<(String, String)>,
    restore_prices: bool,
    restore_skills: bool,
    normalize_preview: bool,
    squad_filter: SquadFilter,
    squad_search: String,
}
fn start_database_job(
    ctx: egui::Context,
    action: database_cache::Action,
) -> std::sync::mpsc::Receiver<Result<database_cache::Loaded, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = database_cache::load(action);
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}
fn default_database_path() -> String {
    for base in ["HOME", "USERPROFILE"] {
        if let Some(home) = std::env::var_os(base) {
            return PathBuf::from(home)
                .join("Downloads")
                .join(database::FILENAME)
                .to_string_lossy()
                .into_owned();
        }
    }
    database::FILENAME.into()
}
impl App {
    fn load(&mut self) {
        match Save::open(Path::new(&self.path)) {
            Ok(s) => {
                self.balance_m = (s.balance / 1_000_000).clamp(0, 100);
                self.quota = s.quota.clamp(0, 100);
                self.cheats = Cheats::default();
                self.player_editor_open = false;
                self.squad_filter = SquadFilter::All;
                self.squad_search.clear();
                self.boost_league = s
                    .boost_benchmarks
                    .current
                    .filter(|n| s.boost_benchmarks.leagues.contains_key(n));
                self.boost_preview = None;
                self.normalize_preview = false;
                self.player = 0;
                self.money_enabled = false;
                self.quota_enabled = false;
                self.message = format!("Loaded {}", s.club);
                self.error = false;
                self.save = Some(s);
            }
            Err(e) => {
                self.message = e;
                self.error = true;
                self.save = None;
                self.boost_preview = None;
            }
        }
    }
    fn choose(&mut self) {
        #[cfg(target_os = "macos")]
        {
            let output=std::process::Command::new("/usr/bin/osascript").args(["-e","POSIX path of (choose file with prompt \"Select a SWOS United career save (.CAR)\")"]).output();
            match output {
                Ok(o) if o.status.success() => {
                    self.path = String::from_utf8_lossy(&o.stdout).trim_end().to_owned();
                    self.load();
                }
                Ok(_) => {}
                Err(e) => {
                    self.message = e.to_string();
                    self.error = true;
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let script = r#"Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter='SWOS career (*.CAR)|*.CAR|All files (*.*)|*.*'; if ($d.ShowDialog() -eq 'OK') { [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; [Console]::WriteLine($d.FileName) }"#;
            match std::process::Command::new("powershell.exe")
                .creation_flags(0x08000000)
                .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
                .output()
            {
                Ok(o) if o.status.success() && !o.stdout.is_empty() => {
                    self.path = String::from_utf8_lossy(&o.stdout).trim_end().to_owned();
                    self.load();
                }
                Ok(o) if !o.status.success() => {
                    self.message =
                        "File picker unavailable. Enter the full save path above.".into();
                    self.error = true;
                }
                Ok(_) => {}
                Err(e) => {
                    self.message =
                        format!("File picker unavailable: {e}. Enter the path manually.");
                    self.error = true;
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            use std::process::Command;
            let zenity = Command::new("zenity")
                .args([
                    "--file-selection",
                    "--title=Select SWOS career",
                    "--file-filter=Career saves | *.CAR *.car",
                ])
                .output();
            let output = match zenity {
                Err(_) => Command::new("kdialog")
                    .args(["--getopenfilename", ".", "*.CAR *.car | SWOS career"])
                    .output(),
                ok => ok,
            };
            match output {
                Ok(o) if o.status.success() && !o.stdout.is_empty() => {
                    self.path = String::from_utf8_lossy(&o.stdout).trim_end().to_owned();
                    self.load();
                }
                Ok(_) => {}
                Err(_) => {
                    self.message="File picker unavailable. Install zenity or kdialog, or enter the full save path above.".into();
                    self.error = false;
                }
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            self.message = "Enter the full save path above, then click Open.".into();
            self.error = false;
        }
    }
    fn apply(&mut self) {
        let Some(s) = &self.save else {
            return;
        };
        self.cheats.balance = self.money_enabled.then_some(self.balance_m * 1_000_000);
        self.cheats.transfers = self.quota_enabled.then_some(self.quota);
        match s.apply(&self.cheats) {
            Ok(Some((backup, count))) => {
                self.load();
                self.message =
                    format!("Saved {count} changed fields. Backup: {}", backup.display());
                self.error = false;
            }
            Ok(None) => {
                self.message = "No changes needed.".into();
                self.error = false;
            }
            Err(e) => {
                self.message = e;
                self.error = true;
            }
        }
        self.confirm = false;
    }
}
fn stars(ui: &mut egui::Ui, n: i64, color: Color32) -> egui::Response {
    // Draw stars as vector shapes so they work with every platform's fonts.
    let (rect, response) = ui.allocate_exact_size(egui::vec2(64.0, 15.0), egui::Sense::hover());
    for i in 0..5 {
        let center = egui::pos2(rect.left() + 6.0 + i as f32 * 12.0, rect.center().y);
        let level = (n - i * 2).clamp(0, 2);
        let scale = if level == 1 { 0.60 } else { 1.0 };
        let points: Vec<_> = (0..10)
            .map(|k| {
                let angle = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
                let r = (if k % 2 == 0 { 6.0 } else { 2.6 }) * scale;
                center + egui::vec2(angle.cos() * r, angle.sin() * r)
            })
            .collect();
        for k in 0..10 {
            ui.painter().add(egui::Shape::convex_polygon(
                vec![center, points[k], points[(k + 1) % 10]],
                if level > 0 {
                    color
                } else {
                    Color32::from_gray(52)
                },
                egui::Stroke::NONE,
            ));
        }
    }
    response
}
const ORIGINAL_COLOR: Color32 = Color32::from_rgb(240, 190, 92);
fn original_label(ui: &mut egui::Ui, value: Option<String>) {
    ui.label(
        RichText::new(format!("Orig. {}", value.unwrap_or_else(|| "—".into())))
            .color(ORIGINAL_COLOR)
            .size(10.0),
    );
}
fn skill_picker(ui: &mut egui::Ui, id: impl std::hash::Hash, raw: &mut i64, original: Option<i64>) {
    let mut value = players::skill_level(*raw);
    egui::ComboBox::from_id_source(id)
        .selected_text(
            RichText::new(value.to_string()).color(if original == Some(value) {
                ORIGINAL_COLOR
            } else {
                Color32::WHITE
            }),
        )
        .width(22.0)
        .show_ui(ui, |ui| {
            for n in 0..=7 {
                let reference = original == Some(n);
                let label = if reference {
                    RichText::new(format!("{n} · original"))
                        .color(ORIGINAL_COLOR)
                        .strong()
                } else {
                    RichText::new(n.to_string())
                };
                ui.selectable_value(&mut value, n, label);
            }
        });
    if value != players::skill_level(*raw) {
        *raw = (*raw & 8) | value;
    }
}
fn price_controls(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    price: &mut i64,
    position: i64,
    original: Option<i64>,
) {
    let cap = players::price_cap(position);
    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if ui
                .add_enabled(*price > 0, egui::Button::new("−").small())
                .clicked()
            {
                *price = (*price - 1).min(cap);
            }
            egui::ComboBox::from_id_source("price")
                .selected_text(RichText::new(players::price(*price)).color(
                    if original == Some(*price) {
                        ORIGINAL_COLOR
                    } else {
                        Color32::WHITE
                    },
                ))
                .width(76.0)
                .show_ui(ui, |ui| {
                    for code in 0..=cap {
                        let label = if original == Some(code) {
                            RichText::new(format!("{} · original", players::price(code)))
                                .color(ORIGINAL_COLOR)
                                .strong()
                        } else {
                            RichText::new(players::price(code))
                        };
                        ui.selectable_value(price, code, label);
                    }
                });
            if ui
                .add_enabled(*price < cap, egui::Button::new("+").small())
                .clicked()
            {
                *price += 1;
            }
        });
    });
}
fn needs_recovery(p: &save::Player) -> bool {
    p.unavailable()
        || p.cards != 0
        || (players::form_can_reset(p.form, p.flags) && p.form != Some(0))
}
fn player_pending(p: &save::Player, i: usize, c: &Cheats) -> bool {
    c.player_edits
        .get(&i)
        .is_some_and(|e| e.price != p.price || e.skills != p.skills)
        || c.shirt_edits.get(&i).is_some_and(|n| *n != p.shirt)
        || ((c.heal || c.recover_players.contains(&i)) && p.unavailable())
        || (c.cards && p.cards != 0)
        || ((c.reset_form || c.reset_form_players.contains(&i))
            && players::form_can_reset(p.form, p.flags)
            && p.form != Some(0))
}
fn squad_matches(
    p: &save::Player,
    i: usize,
    c: &Cheats,
    filter: SquadFilter,
    search: &str,
) -> bool {
    p.name.to_uppercase().contains(search)
        && match filter {
            SquadFilter::All => true,
            SquadFilter::Main => !p.reserve,
            SquadFilter::Reserves => p.reserve,
            SquadFilter::Recovery => needs_recovery(p),
            SquadFilter::Edited => player_pending(p, i, c),
        }
}
fn boost_buttons(ui: &mut egui::Ui, s: &Save, i: usize, cheats: &Cheats, edit: &mut PlayerEdit) {
    // Use current pending row edit as budget baseline for goalie price changes.
    let p = &s.players[i];
    let mut current = cheats.clone();
    current.player_edits.insert(i, edit.clone());
    let prev = boost::step(p.position, edit, false);
    let next = boost::individual(p.position, edit)
        .map(|e| s.limit_boost(e, i, &current))
        .filter(|e| e.price != edit.price || e.skills != edit.skills);
    ui.horizontal(|ui|{
        if ui.add_enabled(prev.is_some(),egui::Button::new("−").small()).on_hover_text("Boost −: lower ability half-level (goalkeeper: one price tier)").clicked(){if let Some(e)=prev{*edit=e;}}
        if ui.add_enabled(next.is_some(),egui::Button::new("+").small()).on_hover_text("Boost +: raise ability half-level; outfield price unchanged (goalkeeper: one price tier)").clicked(){if let Some(e)=next{*edit=e;}}
    });
}
fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(Color32::from_rgb(27, 35, 43))
        .rounding(10.0)
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading(title);
            ui.add_space(5.0);
            body(ui);
        });
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(task) = &self.database_task {
            let result = match task.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Database worker stopped unexpectedly".into()))
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.database_task = None;
                match result {
                    Ok(loaded) => {
                        self.database_status =
                            format!("{} · {} club records", loaded.source, loaded.database.count);
                        self.cached_database_path = Some(loaded.path);
                        self.database_clubs = loaded.database.clubs();
                        self.database = Some(loaded.database);
                        self.boost_preview = None;
                        self.database_error = false;
                        self.normalize_preview = false;
                    }
                    Err(e) => {
                        self.database_status = if self.database.is_some() {
                            format!("{e} · previous reference retained")
                        } else {
                            e
                        };
                        self.database_error = true;
                    }
                }
            }
        }
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(23, 50, 39))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new("SWOS United Career Editor")
                            .size(23.0)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(format!("v{VERSION}"))
                            .color(Color32::from_rgb(151, 220, 176)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(AUTHOR).weak());
                    });
                });
            });
        egui::TopBottomPanel::bottom("footer")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(24, 32, 39))
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.save.is_some(),
                            egui::Button::new(RichText::new("Apply selected changes").strong())
                                .fill(Color32::from_rgb(34, 115, 74)),
                        )
                        .clicked()
                    {
                        self.confirm = true;
                    }
                    if ui
                        .add_enabled(self.save.is_some(), egui::Button::new("Reload / discard"))
                        .clicked()
                    {
                        self.load();
                    }
                    ui.label("Backups are stored in a separate folder.");
                });
                if !self.message.is_empty() {
                    ui.label(RichText::new(&self.message).color(if self.error {
                        Color32::LIGHT_RED
                    } else {
                        Color32::LIGHT_GREEN
                    }));
                }
            });
        egui::CentralPanel::default().show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.label("Career save");
                ui.add_sized([(ui.available_width()-165.0).max(100.0),26.0],egui::TextEdit::singleline(&mut self.path).hint_text("Path to .CAR file"));
                if ui.button("Browse…").clicked(){self.choose();}
                if ui.button("Open").clicked(){self.load();}
            });
            if self.save.is_none(){
                ui.add_space(32.0);
                ui.heading("Open your career");
                ui.label(&self.database_status);
                if self.database_task.is_some(){ui.spinner();}
                if self.database_error && self.database_task.is_none() && ui.button("Retry database download").clicked(){
                    self.database_status="Downloading official reference…".into();
                    self.database_error=false;
                    self.database_task=Some(start_database_job(ctx.clone(),database_cache::Action::Refresh));
                }
                for dir in save_folders() {
                    if let Ok(read)=std::fs::read_dir(dir){
                        for file in read.flatten().filter(|f|f.path().extension().is_some_and(|x|x.eq_ignore_ascii_case("car"))).take(20){
                            if ui.button(file.file_name().to_string_lossy()).on_hover_text(file.path().display().to_string()).clicked(){self.path=file.path().to_string_lossy().into_owned();self.load();}
                        }
                    }
                }
                return;
            }
            let s=self.save.as_ref().unwrap();
            ui.horizontal_wrapped(|ui|{
                ui.heading(RichText::new(&s.club).size(21.0));
                ui.separator();
                ui.label(format!("Balance: €{:.2}M",s.balance as f64/1e6));
                ui.separator();ui.label(format!("{} players",s.players.len()));
                if self.database_task.is_some(){ui.spinner();}
                if self.database.is_some(){ui.label(RichText::new("Reference loaded").color(Color32::LIGHT_GREEN));}
                else {ui.label(RichText::new("Reference unavailable").weak());}
            });
            ui.horizontal(|ui|{
                for (tab,label) in [(Tab::Squad,"Squad"),(Tab::Team,"Team tools"),(Tab::Finances,"Finances"),(Tab::Database,"Database")] {
                    if ui.selectable_value(&mut self.tab,tab,label).clicked(){self.boost_preview=None;self.normalize_preview=false;if tab!=Tab::Squad{self.player_editor_open=false;}}
                }
            });
            ui.separator();
            if self.tab==Tab::Squad {
                egui::Frame::none().fill(Color32::from_rgb(24,40,48)).rounding(6.0).inner_margin(egui::Margin::symmetric(12.0,8.0)).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui|{
                        ui.label(RichText::new("Squad recovery").strong().size(15.0));
                        ui.separator();
                        let injured=s.players.iter().filter(|p|p.unavailable()).count();
                        let carded=s.players.iter().filter(|p|p.cards!=0).count();
                        let out_of_form=s.players.iter().filter(|p|players::form_can_reset(p.form,p.flags)&&p.form!=Some(0)).count();
                        ui.checkbox(&mut self.cheats.heal,format!("Heal / availability ({injured})")).on_hover_text("Queue injury and availability reset; may clear suspensions.");
                        ui.checkbox(&mut self.cheats.cards,format!("Clear cards ({carded})"));
                        ui.checkbox(&mut self.cheats.reset_form,format!("Reset form ({out_of_form})")).on_hover_text("Queue normal form reset to zero; special states are protected.");
                        if ui.button("Queue all").clicked(){self.cheats.heal=true;self.cheats.cards=true;self.cheats.reset_form=true;}
                        if ui.button("Clear recovery").clicked(){self.cheats.heal=false;self.cheats.cards=false;self.cheats.reset_form=false;self.cheats.recover_players.clear();self.cheats.reset_form_players.clear();}
                    });
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui|{
                    ui.add_sized([180.0,25.0],egui::TextEdit::singleline(&mut self.squad_search).hint_text("Search player…"));
                    for (filter,label) in [(SquadFilter::All,"All"),(SquadFilter::Main,"Main squad"),(SquadFilter::Reserves,"Reserves"),(SquadFilter::Recovery,"Needs recovery"),(SquadFilter::Edited,"Edited")] {
                        ui.selectable_value(&mut self.squad_filter,filter,label);
                    }
                    if (self.squad_filter!=SquadFilter::All||!self.squad_search.is_empty())&&ui.button("Clear filters").clicked(){self.squad_filter=SquadFilter::All;self.squad_search.clear();}
                    let pending=s.players.iter().enumerate().filter(|(i,p)|player_pending(p,*i,&self.cheats)).count();
                    ui.separator();
                    ui.label(RichText::new(format!("{pending} players with queued changes")).color(if pending>0{Color32::LIGHT_GREEN}else{Color32::GRAY}));
                });
                ui.collapsing("Legend / how to edit",|ui|{
                    ui.label(RichText::new("Orig. = original 2026/27 database reference (gold).").color(ORIGINAL_COLOR));
                    ui.label("No original: SWOS may have generated a new player or loan, or the identity may differ from the database. Ambiguous or missing references are never used for automatic restores.");
                    ui.label("PA Passing · VE Shooting velocity · HE Heading · TA Tackling · CO Control · SP Speed · FI Finishing. Skills range from 0 to 7; click a cell to choose a level.");
                    ui.label("Ability stars: half stars are small, full stars are large. Price stars are separate estimated value bands. Boost + / − changes outfield ability only; goalkeeper ability follows price.");
                    ui.label("Form: −100 to +100, 0 = neutral. Reset returns normal form to zero; RES (reserve), TRIAL and LOAN are special statuses and cannot be reset here.");
                    ui.label("Market value = editable base price; actual value can vary with form. Wage = saved weekly wage; forecast costs are in Finances. Status recovery resets injury and availability; cards are separate.");
                });
                let query=self.squad_search.trim().to_uppercase();
                let rows:Vec<usize>=s.players.iter().enumerate().filter(|(i,p)|squad_matches(p,*i,&self.cheats,self.squad_filter,&query)).map(|(i,_)|i).collect();
                ui.horizontal(|ui|{
                    ui.label(RichText::new(format!("{} / {} players",rows.len(),s.players.len())).weak());
                    ui.label(RichText::new("Gold Orig. = original database value").color(ORIGINAL_COLOR).size(11.0));
                    if s.ignored_slots>0 {ui.label(RichText::new(format!("{} stale slots ignored",s.ignored_slots)).weak());}
                });
                if rows.is_empty(){ui.centered_and_justified(|ui|{ui.label("No players match these filters.");});}
                else {
                    use egui_extras::{TableBuilder,Column};
                    let table_width=ui.available_width().max(1280.0);
                    let table_height=(ui.available_height()-18.0).max(100.0);
                    egui::ScrollArea::horizontal().id_source("squad_horizontal").show(ui,|ui|{
                        ui.set_width(table_width);
                        ui.spacing_mut().item_spacing=egui::vec2(4.0,3.0);
                        TableBuilder::new(ui).striped(true).resizable(false).drag_to_scroll(false)
                            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                            .column(Column::remainder().at_least(235.0).clip(true))
                            .columns(Column::exact(47.0).clip(true),7)
                            .column(Column::exact(91.0).clip(true)) // ability
                            .column(Column::exact(153.0).clip(true)) // market price
                            .column(Column::exact(79.0).clip(true)) // weekly wages
                            .column(Column::exact(39.0).clip(true)) // goals
                            .column(Column::exact(96.0).clip(true)) // form
                            .column(Column::exact(111.0).clip(true)) // availability
                            .column(Column::exact(76.0).clip(true)) // boost
                            .min_scrolled_height(0.0).max_scroll_height((table_height-30.0).max(80.0))
                            .header(28.0,|mut row|{
                                for (label,tip) in [
                                    ("Player","Click the player's name for shirt number and other details"),
                                    ("PA","Passing"),("VE","Shooting velocity"),("HE","Heading"),("TA","Tackling"),("CO","Ball control"),("SP","Speed"),("FI","Finishing"),
                                    ("Ability","Current and original ability stars"),("Market value","Base price, editable separately from outfield skill"),("Wage/wk","Saved weekly wage"),("Goals","League + cup goals"),("Form","−100 to +100; 0 is neutral"),("Status","Injury, cards and availability"),("Boost","− / + ability, goalkeeper price tier") ]{
                                    row.col(|ui|{ui.label(RichText::new(label).size(12.0).strong()).on_hover_text(tip);});
                                }
                            }).body(|body|{
                                body.rows(42.0,rows.len(),|mut row|{
                                    let i=rows[row.index()]; let p=&s.players[i];
                                    let saved=PlayerEdit{price:p.price,skills:p.skills};
                                    let mut edit=self.cheats.player_edits.get(&i).cloned().unwrap_or_else(||saved.clone());
                                    let match_info=self.database.as_ref().map(|d|d.find(p));
                                    let reference=match match_info{Some(database::Match::Found(o))=>Some(o),_=>None};
                                    let shirt=self.cheats.shirt_edits.get(&i).copied().unwrap_or(p.shirt);
                                    let pending=player_pending(p,i,&self.cheats);
                                    row.set_selected(self.player==i&&self.player_editor_open);
                                    row.col(|ui|{
                                        ui.vertical(|ui|{
                                            ui.spacing_mut().item_spacing.y=1.0;
                                            let name=RichText::new(format!("#{shirt:02}  {}",p.name)).size(13.0).strong().color(if pending{Color32::LIGHT_GREEN}else{Color32::WHITE});
                                            if ui.add(egui::Label::new(name).truncate(true).sense(egui::Sense::click())).on_hover_text("Open player details").clicked(){self.player=i;self.player_editor_open=true;}
                                            ui.horizontal(|ui|{
                                                let role=players::role(p.position);
                                                let color=match p.position{0=>Color32::from_rgb(240,190,92),1..=3=>Color32::from_rgb(133,190,234),4..=6=>Color32::from_rgb(155,214,171),_=>Color32::from_rgb(240,148,138)};
                                                ui.label(RichText::new(role).color(color).strong().size(11.0));
                                                ui.label(RichText::new(players::nationality(p.nationality)).size(11.0).weak());
                                                ui.label(RichText::new(if p.reserve{"Reserve"}else{"Main squad"}).size(11.0).weak());
                                                if pending{ui.label(RichText::new("Edited").color(Color32::LIGHT_GREEN).size(10.0));}
                                                match match_info{
                                                    Some(database::Match::Missing)=>{ui.label(RichText::new("No original").color(ORIGINAL_COLOR).size(10.0)).on_hover_text("Possible SWOS-generated new player or loan, or a reference-data mismatch.");},
                                                    Some(database::Match::Ambiguous)=>{ui.label(RichText::new("Ambiguous").color(ORIGINAL_COLOR).size(10.0)).on_hover_text("Multiple original candidates; not automatically matched.");},
                                                    _=>{}
                                                }
                                            });
                                        });
                                    });
                                    for (k,raw) in edit.skills.iter_mut().enumerate() {
                                        row.col(|ui|{
                                            ui.vertical(|ui|{
                                                ui.spacing_mut().item_spacing.y=1.0;
                                                if p.position==0{ui.label(RichText::new("—").weak());}
                                                else{
                                                    let orig=reference.map(|o|o.skills[k]);
                                                    skill_picker(ui,("squad_skill",i,k),raw,orig);
                                                    original_label(ui,orig.map(|n|n.to_string()));
                                                }
                                            });
                                        });
                                    }
                                    row.col(|ui|{
                                        ui.vertical(|ui|{
                                            ui.spacing_mut().item_spacing.y=2.0;
                                            stars(ui,players::ability_stars(p.position,&edit.skills,edit.price),Color32::from_rgb(148,211,171));
                                            original_label(ui,reference.map(|o|format!("{:.1}★",players::ability_stars(p.position,&o.skills,o.price) as f64/2.0)));
                                        });
                                    });
                                    row.col(|ui|{
                                        ui.vertical(|ui|{
                                            ui.spacing_mut().item_spacing.y=1.0;
                                            price_controls(ui,("row_price",i),&mut edit.price,p.position,reference.map(|o|o.price));
                                            ui.horizontal(|ui|{
                                                ui.spacing_mut().item_spacing.x=3.0;
                                                original_label(ui,reference.map(|o|players::money(o.value)));
                                                stars(ui,players::value_stars(edit.price),Color32::from_rgb(239,181,84));
                                            });
                                        });
                                    });
                                    row.col(|ui|{ui.label(p.weekly_wage.map(|w|format!("€{w}")).unwrap_or_else(||"—".into())).on_hover_text("Saved weekly wage; forecasts in Finances");});
                                    row.col(|ui|{ui.label(p.goals.map(|a|a[0].saturating_add(a[1]).to_string()).unwrap_or_else(||"—".into()));});
                                    row.col(|ui|{
                                        let queued=self.cheats.reset_form_players.contains(&i);
                                        let reset=self.cheats.reset_form||queued;
                                        let normal=players::form_can_reset(p.form,p.flags);
                                        let form=if reset&&normal{Some(0)}else{p.form};
                                        let label=players::special_status(p.form,p.flags).map(str::to_owned).unwrap_or_else(||form.map(|n|format!("{n:+}")).unwrap_or_else(||"—".into()));
                                        let color=match form{Some(v) if v>0=>Color32::LIGHT_GREEN,Some(v) if v<0=>Color32::LIGHT_RED,_=>Color32::GRAY};
                                        ui.horizontal(|ui|{
                                            ui.spacing_mut().item_spacing.x=3.0;
                                            ui.label(RichText::new(label).color(color));
                                            if ui.add_enabled(!self.cheats.reset_form&&normal&&p.form!=Some(0),egui::Button::new(if queued{"Undo"}else{"Reset"}).small()).clicked(){if queued{self.cheats.reset_form_players.remove(&i);}else{self.cheats.reset_form_players.insert(i);}}
                                        });
                                    });
                                    row.col(|ui|{
                                        let queued=self.cheats.recover_players.contains(&i);
                                        let healing=queued||self.cheats.heal;
                                        let (status,color)=if p.unavailable(){if healing{("Queued",Color32::LIGHT_GREEN)}else if p.injury!=0{("Injured",Color32::LIGHT_RED)}else{("Unavailable",Color32::YELLOW)}}else if p.cards!=0&&!self.cheats.cards{("Cards",Color32::YELLOW)}else{("Fit",Color32::LIGHT_GREEN)};
                                        ui.vertical(|ui|{
                                            ui.spacing_mut().item_spacing.y=1.0;
                                            ui.label(RichText::new(status).size(12.0).color(color));
                                            if p.unavailable()&&ui.add_enabled(!self.cheats.heal,egui::Button::new(if queued{"Undo"}else{"Reset"}).small()).clicked(){if queued{self.cheats.recover_players.remove(&i);}else{self.cheats.recover_players.insert(i);}}
                                        });
                                    });
                                    row.col(|ui|{boost_buttons(ui,s,i,&self.cheats,&mut edit);});
                                    if edit.skills!=saved.skills||edit.price!=saved.price{self.cheats.player_edits.insert(i,edit);}else{self.cheats.player_edits.remove(&i);}
                                });
                            });
                    });
                }
            } else {
            egui::ScrollArea::vertical().id_source(self.tab as u8).show(ui,|ui|{
                match self.tab {
                    Tab::Finances=> {
                section(ui,"Finances & transfers",|ui|{
                    ui.checkbox(&mut self.money_enabled,"Set club balance");
                    ui.add_enabled(self.money_enabled,egui::Slider::new(&mut self.balance_m,0..=100).suffix("M"));
                    ui.checkbox(&mut self.quota_enabled,"Set transfer quota");
                    ui.add_enabled(self.quota_enabled,egui::Slider::new(&mut self.quota,0..=100).text("transfers"));
                });
                if let Some(f)=s.finance {
                    section(ui,"Weekly finances",|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.label(format!("Saved wages: €{}",f.weekly_wages));
                            ui.separator();
                            ui.label(format!("Running costs: €{}",f.weekly_running));
                            ui.separator();
                            ui.label(RichText::new(format!("Total / week: €{}",f.weekly_cost())).strong());
                        });
                        ui.label(format!("Season wage bill: €{}",f.weekly_wages*f.wage_divisor));
                        let mut recalc=self.cheats.clone();
                        recalc.recalculate_wages=true;
                        match s.wage_plan(&recalc) {
                            Ok(plan)=>{
                                ui.separator();
                                ui.label(RichText::new("Recalculate wages").strong());
                                ui.label(format!("Weekly wages: €{} → €{} | seasonal: €{} → €{}",f.weekly_wages,plan.projection.wages,f.weekly_wages*f.wage_divisor,plan.projection.wages*f.wage_divisor));
                                ui.label(format!("Running costs: €{} → €{} | weekly total: €{} → €{}",f.weekly_running,plan.projection.running,f.weekly_cost(),plan.projection.total()));
                                if plan.skipped>0 {ui.label(RichText::new(format!("{} special or unknown player wages kept unchanged.",plan.skipped)).color(Color32::YELLOW));}
                                if ui.button(if self.cheats.recalculate_wages{"Undo wage recalculation"}else{"Recalculate all wages on Apply"}).clicked(){self.cheats.recalculate_wages=!self.cheats.recalculate_wages;}
                                if self.cheats.recalculate_wages {ui.label(RichText::new("Payroll repair queued").color(Color32::LIGHT_GREEN));}
                            }
                            Err(e)=>{ui.label(RichText::new(format!("Wage repair unavailable: {e}")).color(Color32::YELLOW));}
                        }
                        ui.label(RichText::new("Standard career rules only. Price and form edits update affected wages automatically when supported. Past expenses and FFP records are not rewritten.").weak());
                        if let Some(p)=s.projection(&self.cheats) {
                            ui.horizontal_wrapped(|ui|{
                                ui.label(format!("Forecast wages: €{}",p.wages));
                                ui.separator();
                                ui.label(format!("Forecast running: €{}",p.running));
                                ui.separator();
                                ui.label(RichText::new(format!("Forecast total: €{}",p.total())).strong());
                            });
                            ui.label(RichText::new("Conservative estimate, default game rates, full wages at base or positive-form value. Discounts and mods may differ. Actual costs update in-game.").weak());
                            let mut limited=self.cheats.weekly_cost_limit.is_some();
                            if ui.checkbox(&mut limited,"Limit weekly costs for boost and manual price increases").changed(){
                                self.cheats.weekly_cost_limit=limited.then_some(f.weekly_cost().max(1000));
                                self.boost_preview=None;
                            }
                            if let Some(limit)=&mut self.cheats.weekly_cost_limit {
                                ui.horizontal(|ui|{
                                    ui.label("Maximum weekly total (€)");
                                    if ui.add(egui::DragValue::new(limit).clamp_range(1000..=20_000_000).speed(1000.0)).changed(){self.boost_preview=None;}
                                });
                                if p.total()>*limit {
                                    ui.label(RichText::new("Projected costs exceed your limit. Boost price increases will be limited; skills can still improve.").color(Color32::YELLOW));
                                }
                            }
                        }
                        if let Some(divisor)=s.safe_divisor(&self.cheats) {
                            if divisor!=f.divisor {
                                ui.label(RichText::new(format!("Finance protection: divisor {} → {} on Apply (prevents known 0x9232 overflow at this value).",f.divisor,divisor)).color(Color32::YELLOW));
                            } else if let Some(v)=f.worst_gate(f.total) {
                                ui.label(RichText::new(format!("Current gate calculation: {v}/65535 · protection enabled")).weak());
                            }
                        }
                        ui.label(RichText::new("SWOS can recalculate wages and the divisor at season change. Recheck the save each season.").weak());
                    });
                }

                    }
                    Tab::Database=> {
                        section(ui,"Original player reference · 2026/27",|ui|{
                    let busy=self.database_task.is_some();
                    ui.horizontal_wrapped(|ui| {
                        if busy {ui.spinner();}
                        let label=ui.label(RichText::new(&self.database_status).color(if self.database_error{Color32::LIGHT_RED}else{Color32::LIGHT_GREEN}));
                        if let Some(path)=&self.cached_database_path {label.on_hover_text(path.display().to_string());}
                        if ui.add_enabled(!busy,egui::Button::new(if self.database.is_some(){"Refresh database"}else{"Download database"})).clicked(){
                            self.database_status="Downloading official reference…".into();
                            self.database_error=false;
                            self.database_task=Some(start_database_job(ctx.clone(),database_cache::Action::Refresh));
                        }
                    });
                    ui.collapsing("Manual import / source",|ui|{
                        ui.hyperlink_to("Official XLSX",database::URL);
                        ui.horizontal(|ui| {
                            ui.add_sized([(ui.available_width()-90.0).max(100.0),24.0],egui::TextEdit::singleline(&mut self.database_path).hint_text("Path to swos-database-2627.xlsx"));
                            if ui.add_enabled(!busy,egui::Button::new("Import")).clicked() {
                                self.database_status="Validating and caching local workbook…".into();
                                self.database_error=false;
                                self.database_task=Some(start_database_job(ctx.clone(),database_cache::Action::Import(PathBuf::from(&self.database_path))));
                            }
                        });
                    });

                            if let Some(db)=&self.database {
                                let count=s.players.iter().filter(|p|matches!(db.find(p),database::Match::Found(_))).count();
                                ui.label(format!("{} club records · {} of {} players matched",db.count,count,s.players.len()));
                            }
                        });
                    }
                    Tab::Team=> {
                        section(ui,"Restore original squad",|ui|{
                            ui.label("Restore selected fields exactly from the official database. Unmatched or special-status players stay unchanged.");
                            ui.horizontal_wrapped(|ui|{
                                if ui.checkbox(&mut self.restore_prices,"Prices (including goalkeeper ability)").changed(){self.normalize_preview=false;}
                                if ui.checkbox(&mut self.restore_skills,"Outfield skills").changed(){self.normalize_preview=false;}
                            });
                            if ui.add_enabled(self.database.is_some()&&(self.restore_prices||self.restore_skills),egui::Button::new("Preview restore")).clicked(){self.normalize_preview=true;self.boost_preview=None;}
                            if self.normalize_preview {
                                if let Some(db)=&self.database {
                                    let effective=s.effective_players(&self.cheats);
                                    let plan=db.restore_plan(&effective,self.restore_prices,self.restore_skills);
                                    let mut projected=self.cheats.clone();projected.player_edits.extend(plan.clone());
                                    ui.label(format!("{} players would change. Values can go up or down.",plan.len()));
                                    if let (Some(before),Some(after))=(s.projection(&self.cheats),s.projection(&projected)){
                                        ui.label(format!("Estimated weekly costs: €{} → €{}",before.total(),after.total()));
                                    }
                                    if ui.add_enabled(!plan.is_empty(),egui::Button::new("Queue restore")).clicked(){
                                        self.cheats.player_edits.extend(plan);self.normalize_preview=false;self.boost_preview=None;
                                        self.message="Original reference changes queued. Review the squad and apply.".into();self.error=false;
                                    }
                                }
                            }
                        });
                        ui.add_space(8.0);
                        section(ui,"Team Boost",|ui|{
                            let old=(self.boost_source,self.boost_league,self.boost_level,self.boost_prices,self.reference_club.clone());
                            ui.horizontal_wrapped(|ui|{
                                for (source,label) in [(BoostSource::DatabaseDivision,"Database · division"),(BoostSource::DatabaseClub,"Database · club"),(BoostSource::Career,"Career opponents"),(BoostSource::Relative,"Relative")] {
                                    ui.selectable_value(&mut self.boost_source,source,label);
                                }
                            });
                            if matches!(self.boost_source,BoostSource::DatabaseDivision|BoostSource::Career) {
                                if let Some(current)=s.boost_benchmarks.current{ui.label(format!("Current career division code: {current}"));}
                                let selected=self.boost_league.map(|n|format!("Division {n}")).unwrap_or_else(||"Choose a division".into());
                                egui::ComboBox::from_id_source("boost_division").selected_text(selected).show_ui(ui,|ui|{
                                    ui.selectable_value(&mut self.boost_league,None,"Choose a division");
                                    for (code,league) in &s.boost_benchmarks.leagues {
                                        ui.selectable_value(&mut self.boost_league,Some(*code),format!("Division {code} · {} career clubs",league.teams.len()));
                                    }
                                });
                                if self.boost_league.is_none(){ui.label(RichText::new("No current division benchmark available. Choose a saved division or a database club.").color(Color32::YELLOW));}
                            } else if self.boost_source==BoostSource::DatabaseClub {
                                ui.horizontal(|ui|{ui.label("Find club");ui.text_edit_singleline(&mut self.reference_filter);});
                                let selected=self.reference_club.as_ref().map(|(l,c)|format!("{c} · {l}")).unwrap_or_else(||"Select a club".into());
                                let filter=self.reference_filter.to_uppercase();
                                egui::ComboBox::from_id_source("db_club").selected_text(selected).width(300.0).show_ui(ui,|ui|{
                                    if filter.len()<2 {ui.label("Type at least two characters of a club or league name.");}
                                    else {
                                        for club in self.database_clubs.iter().filter(|(l,c)|l.to_uppercase().contains(&filter)||c.to_uppercase().contains(&filter)).take(100){
                                            ui.selectable_value(&mut self.reference_club,Some(club.clone()),format!("{} · {}",club.1,club.0));
                                        }
                                    }
                                });
                            }
                            ui.horizontal_wrapped(|ui|{
                                for level in [boost::Level::Modest,boost::Level::Balanced,boost::Level::Strong]{ui.selectable_value(&mut self.boost_level,level,level.label());}
                            });
                            ui.checkbox(&mut self.boost_prices,"Also increase outfield market values using the benchmark");
                            ui.label(RichText::new("Outfield skills and prices are independent. Goalkeeper ability still uses price; financial limits apply.").weak());
                            if old!=(self.boost_source,self.boost_league,self.boost_level,self.boost_prices,self.reference_club.clone()){self.boost_preview=None;}
                            if ui.button("Preview team boost").clicked(){
                                let result=(||->Result<boost::Plan,String>{
                                    let effective=s.effective_players(&self.cheats);
                                    let owned;
                                    let reference=match self.boost_source {
                                        BoostSource::DatabaseDivision=>{
                                            let db=self.database.as_ref().ok_or("Database not loaded")?;
                                            let code=self.boost_league.ok_or("Choose a reference division")?;
                                            let names=s.boost_benchmarks.club_names.get(&code).ok_or("No known clubs in this division")?;
                                            owned=db.division_benchmark(names,&s.club);Some(&owned)
                                        },
                                        BoostSource::DatabaseClub=>{
                                            let db=self.database.as_ref().ok_or("Database not loaded")?;
                                            let (league,club)=self.reference_club.as_ref().ok_or("Choose a reference club")?;
                                            owned=db.club_benchmark(league,club);Some(&owned)
                                        },
                                        BoostSource::Career=>Some(s.boost_benchmarks.leagues.get(&self.boost_league.ok_or("Choose a reference division")?).ok_or("No career opponents")?),
                                        BoostSource::Relative=>None,
                                    };
                                    boost::plan_with_options(&effective,reference,self.boost_level,self.boost_prices,self.boost_source==BoostSource::DatabaseClub)
                                })();
                                match result{
                                    Ok(mut plan)=>{s.limit_team_boost(&mut plan,&self.cheats);self.boost_preview=Some(plan);self.normalize_preview=false;self.error=false;self.message.clear();},
                                    Err(e)=>{self.boost_preview=None;self.message=e;self.error=true;}
                                }
                            }
                            if let Some(plan)=&self.boost_preview {
                                ui.label(format!("{} players improved · average outfield skill total {:.1} → {:.1}",plan.edits.len(),plan.skills_before,plan.skills_after));
                                ui.label(format!("Nominal squad value: {} → {}",players::money(plan.value_before),players::money(plan.value_after)));
                                if plan.peer_teams>0 {ui.label(format!("{} benchmark clubs · {} sparse roles use relative growth",plan.peer_teams,plan.fallback_roles));}
                                let mut projected=self.cheats.clone();projected.player_edits.extend(plan.edits.clone());
                                if let Some(p)=s.projection(&projected){ui.label(format!("Forecast total costs: €{}/week",p.total()));}
                                if ui.add_enabled(!plan.edits.is_empty(),egui::Button::new("Queue team boost").fill(Color32::from_rgb(34,115,74))).clicked(){
                                    self.cheats.player_edits.extend(plan.edits.clone());self.boost_preview=None;
                                    self.message="Team boost queued. Review the squad and apply.".into();self.error=false;
                                }
                            }
                        });
                    }
                    Tab::Squad=>unreachable!(),

                }
            });
            }
                if self.player_editor_open {
                    egui::Window::new("Player editor").id(egui::Id::new("player_editor_window"))
                        .open(&mut self.player_editor_open).default_width(365.0).vscroll(true)
                        .show(ctx, |ui| {
                        let p=&s.players[self.player];
                        ui.heading(&p.name);
                        ui.label(format!("{} · {} · {}",players::nationality(p.nationality),players::role(p.position),if p.reserve{"Reserve"}else{"First team"}));
                        let mut shirt=self.cheats.shirt_edits.get(&self.player).copied().unwrap_or(p.shirt);
                        ui.horizontal(|ui|{
                            ui.label("Shirt number");
                            if ui.add(egui::DragValue::new(&mut shirt).clamp_range(1..=99).speed(0.2)).changed(){
                                if shirt==p.shirt{self.cheats.shirt_edits.remove(&self.player);}else{self.cheats.shirt_edits.insert(self.player,shirt);}
                            }
                        });
                        if shirt>0 && s.players.iter().enumerate().any(|(j,other)|j!=self.player&&self.cheats.shirt_edits.get(&j).copied().unwrap_or(other.shirt)==shirt) {
                            ui.label(RichText::new("Duplicate number. Choose a free number or queue a swap.").color(Color32::YELLOW));
                        }
                        let original=PlayerEdit{skills:p.skills,price:p.price};
                        let mut edit=self.cheats.player_edits.get(&self.player).cloned().unwrap_or_else(||original.clone());
                        if let Some(db)=&self.database {
                            match db.find(p) {
                                database::Match::Found(o)=>{
                                    ui.separator();
                                    ui.label(RichText::new("Original 2026/27 reference").strong());
                                    ui.label(format!("{} · {} · {}",o.club,o.league,players::money(o.value)));
                                    if p.position==0 {ui.label(format!("Original goalkeeper ability code: {}",o.price));}
                                    else {ui.label(format!("PA {} · VE {} · HE {} · TA {} · CO {} · SP {} · FI {}",o.skills[0],o.skills[1],o.skills[2],o.skills[3],o.skills[4],o.skills[5],o.skills[6]));}
                                    ui.horizontal_wrapped(|ui|{
                                        if ui.button("Restore price").clicked(){if let Some(e)=db.restore(p,&edit,true,false){edit=e;}}
                                        if p.position!=0 && ui.button("Restore skills").clicked(){if let Some(e)=db.restore(p,&edit,false,true){edit=e;}}
                                    });
                                },
                                database::Match::Missing=>{ui.label(RichText::new("No original found. May be a SWOS-generated new player or loan, or a database mismatch.").color(ORIGINAL_COLOR));},
                                m=>{ui.label(RichText::new(m.label()).color(ORIGINAL_COLOR));},
                            }
                        }

                        ui.horizontal_wrapped(|ui|{
                            ui.label(format!("Injury: {} · Status: {} · Cards: {}",p.injury,p.status,p.cards));
                            if self.cheats.player_edits.contains_key(&self.player)||self.cheats.shirt_edits.contains_key(&self.player){ui.label(RichText::new("Pending edit").color(Color32::LIGHT_GREEN));}
                        });
                        if let Some(g)=p.goals {ui.label(format!("Goals · League: {} · Cup: {}",g[0],g[1]));}
                        if let Some(f)=p.form {
                            let reset=(self.cheats.reset_form || self.cheats.reset_form_players.contains(&self.player))&&players::form_can_reset(p.form,p.flags);
                            ui.horizontal(|ui|{
                                ui.label(format!("Form: {}",players::special_status(p.form,p.flags).map(str::to_owned).unwrap_or_else(||(if reset{0}else{f}).to_string())));
                                let queued=self.cheats.reset_form_players.contains(&self.player);
                                if ui.add_enabled(!self.cheats.reset_form && f!=0 && players::form_can_reset(p.form,p.flags),egui::Button::new(if queued{"Undo reset"}else{"Reset form"})).clicked(){
                                    if queued{self.cheats.reset_form_players.remove(&self.player);}else{self.cheats.reset_form_players.insert(self.player);}
                                }
                            });
                        }
                        ui.horizontal(|ui|{ui.label("Ability");stars(ui,players::ability_stars(p.position,&edit.skills,edit.price),Color32::from_rgb(148,211,171));});
                        let mut recover=self.cheats.recover_players.contains(&self.player);
                        if ui.add_enabled(p.unavailable()&&!self.cheats.heal,egui::Checkbox::new(&mut recover,"Recover this player")).changed() {
                            if recover{self.cheats.recover_players.insert(self.player);}else{self.cheats.recover_players.remove(&self.player);}
                        }
                        if p.position==0 {
                            ui.label("Goalkeeper: ability is linked to player value. Outfield skills are kept unchanged.");
                        } else {
                            let reference=self.database.as_ref().and_then(|db|match db.find(p){database::Match::Found(o)=>Some(o),_=>None});
                            egui::Grid::new("skills").num_columns(3).striped(true).show(ui,|ui|{
                                ui.strong("Skill");ui.strong("Current");ui.strong("Original");ui.end_row();
                                for (i,k) in SKILLS.iter().enumerate(){
                                    ui.label(*k);
                                    skill_picker(ui,("detail_skill",self.player,i),&mut edit.skills[i],reference.map(|o|o.skills[i]));
                                    original_label(ui,reference.map(|o|o.skills[i].to_string()));
                                    ui.end_row();
                                }
                            });
                            ui.label(RichText::new("Effective skill levels 0–7. Editing preserves the original high bit.").weak());
                        }
                        ui.separator();
                        ui.label(RichText::new("Base market value").strong());
                        let original_price=self.database.as_ref().and_then(|db|match db.find(p){database::Match::Found(o)=>Some(o.price),_=>None});
                        price_controls(ui,("detail_price",self.player),&mut edit.price,p.position,original_price);
                        ui.horizontal(|ui| {ui.label("Value");stars(ui,players::value_stars(edit.price),Color32::from_rgb(239,181,84));});
                        let form=if (self.cheats.reset_form||self.cheats.reset_form_players.contains(&self.player))&&players::form_can_reset(p.form,p.flags){Some(0)}else{p.form};
                        ui.label(format!("Estimated actual value: {}",players::special_status(form,p.flags).map(str::to_owned).or_else(||players::actual_value(edit.price,form,p.flags).map(players::money)).unwrap_or_else(||"—".into())));
                        if let Some(w)=p.weekly_wage{ui.label(format!("Saved weekly wage: €{w}"));}
                        if let Some(w)=s.finance.and_then(|f|f.project(std::iter::once(players::forecast_value(edit.price,form,p.flags)))){ui.label(format!("Estimated full-rate wage: €{}/week",w.wages));}
                        ui.label(RichText::new("Displayed in-game value may also vary with age and other modifiers.").weak());
                        if p.position==0 && edit.price>40 {ui.label(RichText::new("Existing price above €4.5M; lower it to the safe range.").color(Color32::YELLOW));}
                        ui.horizontal(|ui|{
                            ui.label("Boost");boost_buttons(ui,s,self.player,&self.cheats,&mut edit);
                        });
                        if edit.skills!=original.skills||edit.price!=original.price{self.cheats.player_edits.insert(self.player,edit);}else{self.cheats.player_edits.remove(&self.player);}
                        if ui.button("Reset this player's pending changes").clicked(){self.cheats.player_edits.remove(&self.player);self.cheats.shirt_edits.remove(&self.player);self.cheats.recover_players.remove(&self.player);self.cheats.reset_form_players.remove(&self.player);}
                    });
                }
        });
        if self.confirm {
            egui::Window::new("Save career changes?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Close SWOS United before applying changes.");
                    ui.label("The original save is backed up automatically.");
                    if let Some(s) = &self.save {
                        if let (Some(f), Some(divisor)) = (s.finance, s.safe_divisor(&self.cheats))
                        {
                            if f.divisor != divisor {
                                ui.label(format!(
                                    "Financial protection will change gate divisor {} → {}.",
                                    f.divisor, divisor
                                ));
                            }
                        }
                    }
                    if let Some(s) = &self.save {
                        if s.automatic_wages(&self.cheats) {
                            match s.wage_plan(&self.cheats) {
                                Ok(p) => {
                                    ui.label(format!(
                                        "Wages after Apply: €{}/week; {} special wages unchanged.",
                                        p.projection.wages, p.skipped
                                    ));
                                }
                                Err(e) => {
                                    ui.label(
                                        RichText::new(format!("Wages will remain unchanged: {e}"))
                                            .color(Color32::YELLOW),
                                    );
                                }
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.confirm = false;
                        }
                        if ui.button("Create backup and apply").clicked() {
                            self.apply();
                        }
                    });
                });
        }
    }
}
