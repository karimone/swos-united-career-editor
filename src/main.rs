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
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let mut app = App::default();
    if let Some(p) = args.first() {
        app.path = p.clone();
        app.load();
    }
    eframe::run_native(
        &format!("SWOS United Career Editor v{VERSION}"),
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1220.0, 880.0])
                .with_min_inner_size([980.0, 650.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = egui::Visuals::dark();
            style.visuals.panel_fill = Color32::from_rgb(19, 25, 32);
            style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 48, 56);
            style.visuals.selection.bg_fill = Color32::from_rgb(40, 115, 78);
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            cc.egui_ctx.set_style(style);
            Box::new(app)
        }),
    )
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
    message: String,
    error: bool,
    confirm: bool,
}
impl App {
    fn load(&mut self) {
        match Save::open(Path::new(&self.path)) {
            Ok(s) => {
                self.balance_m = (s.balance / 1_000_000).clamp(0, 100);
                self.quota = s.quota.clamp(0, 100);
                self.cheats = Cheats::default();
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
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(23, 50, 39))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("SWOS UNITED")
                        .color(Color32::from_rgb(151, 220, 176))
                        .size(13.0)
                        .strong(),
                );
                ui.heading(RichText::new("Career Editor").size(28.0).strong());
                ui.label(format!("Version {VERSION}  •  {AUTHOR} ({EMAIL})"));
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
            egui::ScrollArea::vertical().show(ui,|ui|{
                ui.horizontal(|ui|{
                    ui.label("Career save");
                    ui.add_sized([ui.available_width()-160.0,26.0],egui::TextEdit::singleline(&mut self.path).hint_text("Path to .CAR file"));
                    if ui.button("Browse…").clicked(){self.choose();}
                    if ui.button("Open").clicked(){self.load();}
                });
                if self.save.is_none(){
                    ui.add_space(70.0);
                    ui.vertical_centered(|ui|{
                        ui.heading("Open your career");
                        ui.label("Select a SWOS United .CAR file to view your club and choose cheats.");
                        ui.add_space(12.0);
                        if ui.button("Browse saved careers").clicked(){self.choose();}
                        for dir in save_folders() {
                            if let Ok(read)=std::fs::read_dir(dir){
                                for file in read.flatten().filter(|f|f.path().extension().is_some_and(|x|x.eq_ignore_ascii_case("car"))).take(20){
                                    if ui.button(file.file_name().to_string_lossy()).on_hover_text(file.path().display().to_string()).clicked(){self.path=file.path().to_string_lossy().into_owned();self.load();}
                                }
                            }
                        }
                    });return;
                }
                let s=self.save.as_ref().unwrap();
                ui.heading(RichText::new(&s.club).size(24.0));
                ui.horizontal(|ui|{
                    ui.label(RichText::new(format!("Balance: {:.2}M",s.balance as f64/1e6)).strong());
                    ui.separator();ui.label(format!("{} players",s.players.len()));ui.separator();
                    ui.label(format!("{} transfers",s.quota));ui.separator();ui.label(if s.ffp{"FFP enabled"}else{"FFP disabled"});
                });
                ui.columns(2,|cols|{
                    section(&mut cols[0],"Finances & transfers",|ui|{
                        ui.checkbox(&mut self.money_enabled,"Set club balance");
                        ui.add_enabled(self.money_enabled,egui::Slider::new(&mut self.balance_m,0..=100).suffix("M"));
                        ui.checkbox(&mut self.quota_enabled,"Set transfer quota");
                        ui.add_enabled(self.quota_enabled,egui::Slider::new(&mut self.quota,0..=100).text("transfers"));
                        ui.checkbox(&mut self.cheats.ffp,"Disable Financial Fair Play");
                    });
                    section(&mut cols[1],"Squad recovery",|ui|{
                        let injured=s.players.iter().filter(|p|p.unavailable()).count();
                        let carded=s.players.iter().filter(|p|p.cards!=0).count();
                        ui.checkbox(&mut self.cheats.heal,format!("Heal / reset availability ({injured})"));
                        ui.checkbox(&mut self.cheats.cards,format!("Clear cards ({carded})"));
                        ui.label(RichText::new("Resets injury and status for your club; may also clear suspensions.").weak());
                        if ui.button("Select recovery cheats").clicked(){self.cheats.heal=true;self.cheats.cards=true;}
                    });
                });
                ui.columns(2, |cols| {
                    section(&mut cols[0], "Squad overview", |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(format!("{} players · click any player to edit", s.players.len()));
                        egui::Grid::new("squad_table").num_columns(5).striped(true)
                            .spacing([8.0, 3.0]).show(ui, |ui| {
                            for heading in ["# / Player", "Role", "Base value", "Status", "Squad"] {
                                ui.label(RichText::new(heading).strong().size(12.0));
                            }
                            ui.end_row();
                            for (i,p) in s.players.iter().enumerate() {
                                let pending=self.cheats.player_edits.get(&i);
                                let recovering=self.cheats.heal || self.cheats.recover_players.contains(&i);
                                let display_price=pending.map(|e|e.price).unwrap_or(p.price);
                                let label=format!("#{} {}",p.shirt,p.name);
                                let name=RichText::new(label).size(12.0);
                                if ui.selectable_label(self.player==i,name).clicked(){self.player=i;}
                                ui.label(RichText::new(players::role(p.position)).size(12.0));
                                let value=RichText::new(players::price(display_price)).size(12.0);
                                ui.label(if pending.is_some_and(|e|e.price!=p.price){value.color(Color32::LIGHT_GREEN)}else{value});
                                let (status,color)=if p.unavailable(){
                                    if recovering{("Recovery queued",Color32::LIGHT_GREEN)}
                                    else{("Unavailable",Color32::LIGHT_RED)}
                                }else if p.cards!=0 && !self.cheats.cards{("Cards",Color32::YELLOW)}
                                else{("Fit",Color32::LIGHT_GREEN)};
                                ui.label(RichText::new(status).size(12.0).color(color))
                                    .on_hover_text(format!("Injury: {} · Status: {} · Cards: {}",p.injury,p.status,p.cards));
                                ui.label(RichText::new(if p.reserve{"Reserve"}else{"First team"}).size(12.0).weak());
                                ui.end_row();
                            }
                        });
                    });
                    section(&mut cols[1], "Player editor", |ui| {
                        let p=&s.players[self.player];
                        ui.heading(&p.name);
                        ui.label(format!("#{} · {} · {}",p.shirt,players::role(p.position),if p.reserve{"Reserve"}else{"First team"}));
                        let original=PlayerEdit{skills:p.skills,price:p.price};
                        let mut edit=self.cheats.player_edits.get(&self.player).cloned().unwrap_or_else(||original.clone());
                        ui.horizontal_wrapped(|ui|{
                            ui.label(format!("Injury: {} · Status: {} · Cards: {}",p.injury,p.status,p.cards));
                            if self.cheats.player_edits.contains_key(&self.player){ui.label(RichText::new("Pending edit").color(Color32::LIGHT_GREEN));}
                        });
                        let mut recover=self.cheats.recover_players.contains(&self.player);
                        if ui.add_enabled(p.unavailable()&&!self.cheats.heal,egui::Checkbox::new(&mut recover,"Recover this player")).changed() {
                            if recover{self.cheats.recover_players.insert(self.player);}else{self.cheats.recover_players.remove(&self.player);}
                        }
                        if p.position==0 {
                            ui.label("Goalkeeper: ability is linked to player value. Outfield skills are kept unchanged.");
                        } else {
                            egui::Grid::new("skills").num_columns(2).striped(true).show(ui,|ui|{
                                for (i,k) in SKILLS.iter().enumerate(){ui.label(*k);ui.add(egui::Slider::new(&mut edit.skills[i],0..=15));ui.end_row();}
                            });
                        }
                        ui.separator();
                        ui.label(RichText::new("Base market value").strong());
                        egui::ComboBox::from_id_source("price_tiers").selected_text(format!("{}  (code {})",players::price(edit.price),edit.price)).width(220.0).show_ui(ui,|ui|{
                            for code in 0..=49 {ui.selectable_value(&mut edit.price,code,format!("{}  (code {code})",players::price(code)));}
                        });
                        ui.label(RichText::new("Displayed in-game value may vary with form. Code 49 is the top tier.").weak());
                        if p.position==0 && edit.price>40 {ui.label(RichText::new("Above €4.5M: older SWOS versions had goalkeeper animation issues. Not verified in United.").color(Color32::YELLOW));}
                        if edit.skills!=original.skills||edit.price!=original.price{self.cheats.player_edits.insert(self.player,edit);}else{self.cheats.player_edits.remove(&self.player);}
                        if ui.button("Reset this player's pending changes").clicked(){self.cheats.player_edits.remove(&self.player);self.cheats.recover_players.remove(&self.player);}
                    });
                });
            });
        });
        if self.confirm {
            egui::Window::new("Save career changes?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Close SWOS United before applying changes.");
                    ui.label("The original save is backed up automatically.");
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
