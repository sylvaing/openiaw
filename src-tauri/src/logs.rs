//! Gestion des logs de debug : niveau à chaud, ouverture du dossier,
//! export ZIP sur le Bureau avec notification.
//!
//! Objectif : pouvoir diagnostiquer un problème terrain uniquement à
//! partir de l'archive exportée (logs + rapport de diagnostic).

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

/// Change le niveau de log à chaud (`error|warn|info|debug|trace`).
/// Le plugin est construit en Trace ; ce filtre global fait le tri.
#[tauri::command]
pub fn set_log_level(level: String) -> Result<(), String> {
    let filter = match level.as_str() {
        "error" => log::LevelFilter::Error,
        "warn" => log::LevelFilter::Warn,
        "info" => log::LevelFilter::Info,
        "debug" => log::LevelFilter::Debug,
        "trace" => log::LevelFilter::Trace,
        other => return Err(format!("niveau inconnu : {other}")),
    };
    log::set_max_level(filter);
    log::info!("niveau de log : {level}");
    Ok(())
}

/// Ouvre le dossier des logs dans le Finder/Explorateur.
#[tauri::command]
pub fn open_logs_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(dir.to_string_lossy().as_ref(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Exporte les logs en ZIP sur le Bureau et notifie l'utilisateur.
/// Retourne le chemin de l'archive (affiché aussi en toast dans l'UI).
#[tauri::command]
pub fn export_logs_zip(app: AppHandle) -> Result<String, String> {
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let desktop = app.path().desktop_dir().map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M");
    let dest = desktop.join(format!("openiaw-logs-{stamp}.zip"));
    let report = diagnostic_report(&app);
    zip_logs(&log_dir, &report, &dest).map_err(|e| e.to_string())?;
    log::info!("logs exportés : {}", dest.display());
    let _ = app
        .notification()
        .builder()
        .title("OpenIAW")
        .body(format!(
            "Logs exportés sur le Bureau : {}",
            file_name(&dest)
        ))
        .show();
    Ok(dest.to_string_lossy().into_owned())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Rapport de diagnostic embarqué dans l'archive.
fn diagnostic_report(app: &AppHandle) -> String {
    let ports: Vec<String> = iaw_core::serial::list_ports()
        .into_iter()
        .map(|p| {
            format!(
                "  - {}{}{}",
                p.name,
                p.usb
                    .map(|(v, i)| format!(" (USB {v:04x}:{i:04x})"))
                    .unwrap_or_default(),
                if p.is_ftdi { " [FTDI]" } else { "" }
            )
        })
        .collect();
    format!(
        "OpenIAW — rapport de diagnostic\n\
         version : {}\n\
         tauri   : {}\n\
         OS      : {} ({})\n\
         date    : {}\n\
         niveau de log : {}\n\
         ports série :\n{}\n",
        app.package_info().version,
        tauri::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        log::max_level(),
        if ports.is_empty() {
            "  (aucun)".to_string()
        } else {
            ports.join("\n")
        }
    )
}

/// Construit l'archive : tous les fichiers du dossier de logs (plat),
/// plus le rapport de diagnostic. Fonction indépendante de Tauri,
/// testée unitairement.
pub fn zip_logs(log_dir: &Path, report: &str, dest: &Path) -> std::io::Result<()> {
    let file = File::create(dest)?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    zip.start_file("rapport-diagnostic.txt", options)?;
    zip.write_all(report.as_bytes())?;
    if let Ok(entries) = std::fs::read_dir(log_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let mut content = Vec::new();
            if File::open(&path)
                .and_then(|mut f| f.read_to_end(&mut content))
                .is_err()
            {
                continue; // fichier illisible : on ne bloque pas l'export
            }
            zip.start_file(format!("logs/{}", file_name(&path)), options)?;
            zip.write_all(&content)?;
        }
    }
    zip.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::ZipArchive;

    #[test]
    fn zip_contains_report_and_log_files() {
        let dir = std::env::temp_dir().join("openiaw-test-logs");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("openiaw.log"), "ligne de log\n").unwrap();
        std::fs::write(dir.join("ancien.log"), "vieux log\n").unwrap();
        let dest = dir.join("export.zip");
        zip_logs(&dir.join(""), "rapport de test", &dest).unwrap();

        let mut archive = ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"rapport-diagnostic.txt".to_string()));
        assert!(names.contains(&"logs/openiaw.log".to_string()));
        assert!(names.contains(&"logs/ancien.log".to_string()));

        let mut report = String::new();
        archive
            .by_name("rapport-diagnostic.txt")
            .unwrap()
            .read_to_string(&mut report)
            .unwrap();
        assert_eq!(report, "rapport de test");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_works_with_missing_log_dir() {
        let dir = std::env::temp_dir().join("openiaw-test-logs-missing");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("export.zip");
        // Dossier de logs inexistant : l'archive contient au moins le rapport.
        zip_logs(&dir.join("nexiste-pas"), "rapport seul", &dest).unwrap();
        let mut archive = ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        assert_eq!(archive.len(), 1);
        assert_eq!(
            archive.by_index(0).unwrap().name(),
            "rapport-diagnostic.txt"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
