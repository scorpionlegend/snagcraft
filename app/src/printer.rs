use std::path::PathBuf;

/// Folder watched for documents printed to the "SnagCraft" printer.
pub fn inbox_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("SnagCraft").join("print-inbox")
}

/// The file the virtual printer writes each job to.
pub fn inbox_file() -> PathBuf {
    inbox_dir().join("print.pdf")
}

pub fn supported() -> bool {
    cfg!(target_os = "windows")
}

/// A freshly printed PDF, ready to be opened.
pub struct PendingPrint {
    pub modified: std::time::SystemTime,
    pub bytes: Vec<u8>,
}

/// Check the printer inbox for a new, complete PDF.
pub fn pending_print(since: Option<std::time::SystemTime>) -> Option<PendingPrint> {
    let path = inbox_file();
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() == 0 {
        return None;
    }
    let modified = meta.modified().ok()?;
    if Some(modified) == since {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() < 100 {
        return None; // still being written
    }
    Some(PendingPrint { modified, bytes })
}

/// Remove the inbox file once it has been opened.
pub fn clear_inbox() {
    let _ = std::fs::remove_file(inbox_file());
}

#[cfg(target_os = "windows")]
pub fn is_installed() -> bool {
    std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "if (Get-Printer -Name 'SnagCraft' -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
pub fn is_installed() -> bool {
    false
}

#[cfg(target_os = "windows")]
fn run_elevated(script: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join("snagcraft_printer.ps1");
    std::fs::write(&path, script).map_err(|e| format!("could not write the setup script: {e}"))?;
    let escaped = path.display().to_string().replace('\'', "''");
    let cmd = format!(
        "Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{escaped}'"
    );
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd])
        .status()
        .map_err(|e| format!("could not start PowerShell: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("the permission prompt was cancelled or the setup failed".into())
    }
}

/// Create the "SnagCraft" virtual printer (asks for administrator permission once).
pub fn install() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let dir = inbox_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
        let port = inbox_file().display().to_string().replace('\'', "''");
        let dir_s = dir.display().to_string().replace('\'', "''");
        let script = format!(
            r#"$ErrorActionPreference = 'Stop'
$name = 'SnagCraft'
$driver = 'Microsoft Print To PDF'
$port = '{port}'
New-Item -ItemType Directory -Force -Path '{dir_s}' | Out-Null
if (Get-Printer -Name $name -ErrorAction SilentlyContinue) {{ Remove-Printer -Name $name }}
if (Get-Printer -Name 'Snag Editor' -ErrorAction SilentlyContinue) {{ Remove-Printer -Name 'Snag Editor' }}
if (Get-PrinterPort -Name $port -ErrorAction SilentlyContinue) {{ Remove-PrinterPort -Name $port }}
Add-PrinterPort -Name $port
Add-Printer -Name $name -DriverName $driver -PortName $port
"#
        );
        run_elevated(&script)?;
        if is_installed() {
            Ok("\"SnagCraft\" printer installed. Print anything to it and it opens here.".into())
        } else {
            Err("The printer was not installed (the permission prompt may have been cancelled).".into())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Printer setup is currently only available on Windows.".into())
    }
}

/// Remove the "SnagCraft" virtual printer.
pub fn uninstall() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let port = inbox_file().display().to_string().replace('\'', "''");
        let script = format!(
            r#"$ErrorActionPreference = 'SilentlyContinue'
Remove-Printer -Name 'SnagCraft'
Remove-PrinterPort -Name '{port}'
"#
        );
        run_elevated(&script)?;
        if is_installed() {
            Err("The printer is still installed.".into())
        } else {
            Ok("\"SnagCraft\" printer removed.".into())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Printer setup is currently only available on Windows.".into())
    }
}
