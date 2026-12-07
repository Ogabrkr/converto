use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Processo filho sem abrir janela de console.
pub fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// `dir/stem.ext`, ou `dir/stem (1).ext`, `(2)`… se já existir. Nunca sobrescreve.
pub fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}).{ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

/// Pasta nova `dir/nome`, ou `dir/nome (1)`… se já existir.
pub fn unique_dir(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    (1..).map(|n| dir.join(format!("{name} ({n})"))).find(|p| !p.exists()).unwrap()
}

/// Abre o Explorer com o arquivo selecionado.
pub fn reveal(path: &str) {
    let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn();
}

/// Abre o arquivo/pasta com o programa padrão do Windows.
pub fn open(path: &str) {
    let _ = Command::new("explorer.exe").raw_arg(format!("\"{path}\"")).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nao_sobrescreve() {
        let d = std::env::temp_dir().join(format!("converto-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let a = unique_path(&d, "x", "mp3");
        assert_eq!(a.file_name().unwrap(), "x.mp3");
        std::fs::write(&a, b"1").unwrap();
        let b = unique_path(&d, "x", "mp3");
        assert_eq!(b.file_name().unwrap(), "x (1).mp3");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
