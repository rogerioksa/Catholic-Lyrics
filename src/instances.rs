//! Detecção de telas de apresentação do Catholic Lyrics abertas em paralelo.
//!
//! O apresentador roda em um processo separado do editor. Cada processo
//! registra um marcador em `instancias/` com PID e papel (`editor` ou
//! `apresentador`); a contagem de “telas de apresentação” considera os
//! apresentadores vivos (incluindo esta instância quando ela é o apresentador).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Papel da instância atual do aplicativo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppRole {
    /// Janela principal de edição/montagem.
    Editor,
    /// Processo do apresentador (console + palco de projeção).
    Presenter,
}

impl AppRole {
    fn label(self) -> &'static str {
        match self {
            AppRole::Editor => "editor",
            AppRole::Presenter => "apresentador",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "editor" => Some(AppRole::Editor),
            "apresentador" => Some(AppRole::Presenter),
            _ => None,
        }
    }
}

/// Nome do executável atual (ex.: `catholic-lyrics.exe`).
pub fn current_exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "catholic-lyrics.exe".to_string())
}

/// Pasta dos marcadores das instâncias abertas (em `%TEMP%`, para não
/// poluir a pasta de dados do aplicativo).
pub fn instances_dir() -> PathBuf {
    std::env::temp_dir().join("catholic-lyrics-instances")
}

/// Registra esta instância (PID + papel) e devolve o caminho do marcador.
/// Também limpa marcadores antigos de processos que já não existem.
pub fn register_instance(role: AppRole) -> Option<PathBuf> {
    let dir = instances_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let alive = alive_process_ids();
    let self_pid = std::process::id();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some((pid, _)) = parse_role_file(&path)
                && pid != self_pid
                && !alive.contains(&pid)
            {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    let path = dir.join(format!("{}-{}.role", self_pid, role.label()));
    std::fs::write(&path, role.label()).ok()?;
    Some(path)
}

/// Remove o marcador desta instância ao fechar o aplicativo.
pub fn unregister_instance(path: &Path) {
    let _ = std::fs::remove_file(path);
}

fn parse_role_file(path: &Path) -> Option<(u32, AppRole)> {
    if path.extension().and_then(|ext| ext.to_str()) != Some("role") {
        return None;
    }
    let stem = path.file_stem().and_then(|stem| stem.to_str())?;
    let (pid_text, role_text) = stem.split_once('-')?;
    let pid = pid_text.parse::<u32>().ok()?;
    let role = AppRole::parse(role_text)?;
    Some((pid, role))
}

/// Quantas telas de apresentação (processos do apresentador) estão abertas,
/// incluindo esta instância quando ela é o apresentador. A contagem lê os
/// marcadores de instâncias vivas do mesmo executável.
pub fn count_presentation_screens(self_role: AppRole) -> usize {
    let alive = alive_process_ids();
    let self_pid = std::process::id();
    let mut count = 0usize;
    if let Ok(entries) = std::fs::read_dir(instances_dir()) {
        for entry in entries.flatten() {
            let Some((pid, role)) = parse_role_file(&entry.path()) else {
                continue;
            };
            if role != AppRole::Presenter {
                continue;
            }
            if pid == self_pid || alive.contains(&pid) {
                count += 1;
            }
        }
    }
    if count == 0 && self_role == AppRole::Presenter {
        1
    } else {
        count
    }
}

/// PIDs vivos de processos com o mesmo nome de executável (inclui o atual).
fn alive_process_ids() -> HashSet<u32> {
    let mut pids = process_ids_for_exe(&current_exe_name().to_lowercase());
    pids.insert(std::process::id());
    pids
}

#[cfg(windows)]
fn process_ids_for_exe(target_lower: &str) -> HashSet<u32> {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    let mut pids = HashSet::new();
    // SAFETY: snapshot da lista de processos; o handle é fechado no fim.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot == 0 {
        return pids;
    }
    let mut entry = ProcessEntry32W {
        dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0; 260],
    };
    // SAFETY: `entry` é uma estrutura PROCESSENTRY32W válida e persistente.
    unsafe {
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let end = entry
                    .sz_exe_file
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(entry.sz_exe_file.len());
                let name = String::from_utf16_lossy(&entry.sz_exe_file[..end]).to_lowercase();
                if name == target_lower {
                    pids.insert(entry.th32_process_id);
                }
                entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    pids
}

#[cfg(not(windows))]
fn process_ids_for_exe(_target_lower: &str) -> HashSet<u32> {
    let mut pids = HashSet::new();
    pids.insert(std::process::id());
    pids
}

#[cfg(windows)]
const INVALID_HANDLE_VALUE: isize = -1;

/// PROCESSENTRY32W (Win32).
#[cfg(windows)]
#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
    fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
    fn CloseHandle(h_object: isize) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_exe_name_is_not_empty() {
        assert!(!current_exe_name().is_empty());
    }

    #[test]
    fn role_marker_roundtrip_and_counting() {
        assert_eq!(AppRole::parse("editor"), Some(AppRole::Editor));
        assert_eq!(AppRole::parse("apresentador"), Some(AppRole::Presenter));
        assert_eq!(AppRole::parse("outro"), None);

        // O apresentador sempre se conta ao menos uma vez.
        assert!(count_presentation_screens(AppRole::Presenter) >= 1);

        // Marcador de outro processo inexistente não é contado.
        let dir = instances_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("999999999-apresentador.role");
        std::fs::write(&fake, "apresentador").unwrap();
        let count = count_presentation_screens(AppRole::Editor);
        let _ = std::fs::remove_file(&fake);
        assert!(count <= 1);
    }
}
