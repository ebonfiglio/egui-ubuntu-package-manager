use eframe::egui::{self, ScrollArea, Ui};
use std::collections::HashSet;
use std::fmt::Display;
use std::process::Command;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Ubuntu Package Manager",
        options,
        Box::new(|_cc| Box::<AppState>::default()),
    )
}

struct AppState {
    flatpak_packages: Vec<Package>,
    apt_packages: Vec<Package>,
    snap_packages: Vec<Package>,
    current_page: Page,
    name_search: String,
    include_system: bool,
    loaded: bool,
}

#[derive(Debug, Clone)]
struct Package {
    source: Source,
    name: String,
    version: String,
    is_system: bool,
}

#[derive(Debug, Clone)]
enum Source {
    Flatpak,
    Apt,
    Snap,
}

impl Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Flatpak => write!(f, "Flatpak"),
            Source::Apt => write!(f, "APT"),
            Source::Snap => write!(f, "Snap"),
        }
    }
}

#[derive(Debug, Clone)]
struct PackageLists {
    flatpak_packages: Vec<Package>,
    apt_packages: Vec<Package>,
    snap_packages: Vec<Package>,
}

#[derive(Debug, Clone)]
enum Page {
    Apt,
    Flatpak,
    Snap,
    All,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            flatpak_packages: Vec::new(),
            apt_packages: Vec::new(),
            snap_packages: Vec::new(),
            current_page: Page::Apt,
            name_search: String::new(),
            include_system: false,
            loaded: false,
        }
    }
}

impl AppState {
    fn load_all_packages(&mut self) {
        if let Ok(packages) = load_apt() {
            self.apt_packages = packages;
        }

        if let Ok(packages) = load_flatpak() {
            self.flatpak_packages = packages;
        }

        if let Ok(packages) = load_snap() {
            self.snap_packages = packages;
        }

        self.loaded = true;
    }

    fn get_all_packages(&self) -> Vec<&Package> {
        let mut all = Vec::new();
        all.extend(self.apt_packages.iter());
        all.extend(self.flatpak_packages.iter());
        all.extend(self.snap_packages.iter());
        all
    }
}

impl eframe::App for AppState {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.loaded {
            self.load_all_packages();
        }

        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .exact_width(120.0)
            .show(ctx, |ui| {
                ui.add_space(10.0);

                ui.add_space(10.0);

                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    let button_width = ui.available_width() - 20.0;

                    ui.add_space(5.0);
                    if ui
                        .add_sized([button_width, 30.0], egui::Button::new("Apt"))
                        .clicked()
                    {
                        self.current_page = Page::Apt;
                    }

                    ui.add_space(5.0);
                    if ui
                        .add_sized([button_width, 30.0], egui::Button::new("Flatpak"))
                        .clicked()
                    {
                        self.current_page = Page::Flatpak;
                    }

                    ui.add_space(5.0);
                    if ui
                        .add_sized([button_width, 30.0], egui::Button::new("Snap"))
                        .clicked()
                    {
                        self.current_page = Page::Snap;
                    }

                    ui.add_space(5.0);
                    if ui
                        .add_sized([button_width, 30.0], egui::Button::new("All"))
                        .clicked()
                    {
                        self.current_page = Page::All;
                    }
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.current_page {
            Page::Apt => {
                ui.heading("APT Packages");
                ui.separator();
                let packages: Vec<&Package> = self.apt_packages.iter().collect();
                get_scrollable(ui, &packages, "apt_grid");
            }
            Page::Flatpak => {
                let packages: Vec<&Package> = self.flatpak_packages.iter().collect();
                get_scrollable(ui, &packages, "flatpak_grid");
            }
            Page::Snap => {
                let packages: Vec<&Package> = self.snap_packages.iter().collect();
                get_scrollable(ui, &packages, "snap_grid");
            }
            Page::All => {
                let packages = self.get_all_packages();
                get_scrollable(ui, &packages, "all_grid");
            }
        });
    }
}

fn get_scrollable(ui: &mut Ui, packages: &Vec<&Package>, grid_id: &str) {
    ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new(grid_id)
            .striped(true)
            .min_col_width(200.0)
            .show(ui, |ui| {
                ui.strong("Package Name");
                ui.strong("Version");
                ui.end_row();

                for pkg in packages {
                    ui.label(&pkg.name);
                    ui.label(&pkg.version);
                    ui.end_row();
                }
            });
    });
}

fn run_cmd(bin: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run `{bin}`: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "`{}` exited with {}{}",
            bin,
            out.status,
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        ));
    }

    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn load_manual_set() -> Result<HashSet<String>, String> {
    let out = run_cmd("apt-mark", &["showmanual"])?;

    Ok(out
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

pub fn load_apt() -> Result<Vec<Package>, String> {
    let manual = load_manual_set()?;

    let stdout = run_cmd("dpkg-query", &["-W", "-f=${Package}\t${Version}\n"])?;

    let mut pkgs = Vec::new();

    for line in stdout.lines() {
        let mut parts = line.split('\t');

        let name = parts.next().unwrap_or("").trim();
        let version = parts.next().unwrap_or("").trim();

        if name.is_empty() {
            continue;
        }

        let is_manual = manual.contains(name);
        let is_lib = name.starts_with("lib");
        let is_meta = name.starts_with("linux-")
            || name.starts_with("language-pack-")
            || name.ends_with("-data")
            || name.ends_with("-common");

        pkgs.push(Package {
            source: Source::Apt,
            name: name.to_string(),
            version: version.to_string(),
            is_system: !(is_manual && !is_lib && !is_meta),
        });
    }

    Ok(pkgs)
}

pub fn load_flatpak() -> Result<Vec<Package>, String> {
    let stdout = run_cmd(
        "flatpak",
        &[
            "list",
            "--app",
            "--columns=application,version,branch,origin",
        ],
    )?;

    let mut pkgs = Vec::new();

    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.is_empty() {
            continue;
        }

        let name = cols.get(0).unwrap_or(&"").trim();
        let version = cols.get(1).unwrap_or(&"").trim();

        if name.is_empty() {
            continue;
        }

        pkgs.push(Package {
            source: Source::Flatpak,
            name: name.to_string(),
            version: version.to_string(),
            is_system: false,
        });
    }

    Ok(pkgs)
}

pub fn load_snap() -> Result<Vec<Package>, String> {
    let stdout = run_cmd("snap", &["list"])?;

    let mut pkgs = Vec::new();

    for (i, line) in stdout.lines().enumerate() {
        if i == 0 {
            continue;
        }

        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }

        let name = cols[0];
        let version = cols[1];
        let notes = cols.last().unwrap_or(&"");

        pkgs.push(Package {
            source: Source::Snap,
            name: name.to_string(),
            version: version.to_string(),
            is_system: is_snap_runtime(name, notes),
        });
    }

    Ok(pkgs)
}

fn is_snap_runtime(name: &str, notes: &str) -> bool {
    if notes.contains("base") || notes.contains("kernel") || notes.contains("gadget") {
        return true;
    }

    name.starts_with("core")
        || name.starts_with("gnome-")
        || name.starts_with("gtk-")
        || name.starts_with("mesa-")
}
