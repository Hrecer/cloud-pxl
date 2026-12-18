use std::path::PathBuf;
use std::sync::OnceLock;

/// 数据目录只探测一次并缓存：WebView2 用户数据目录跟随 exe，状态便携。
static APPDATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 数据目录：存放按 exe 位置隔离的 WebView2 用户数据目录。
/// 优先使用 exe 所在目录；不可写时回退到 `%APPDATA%\Cloud Pxl`。
pub fn appdata_dir() -> PathBuf {
    APPDATA_DIR
        .get_or_init(|| {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let probe = dir.join(".cloud-pxl-write-test");
                    if std::fs::write(&probe, b"").is_ok() {
                        let _ = std::fs::remove_file(&probe);
                        return dir.to_path_buf();
                    }
                }
            }
            let base = std::env::var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("."));
            let dir = base.join("Cloud Pxl");
            let _ = std::fs::create_dir_all(&dir);
            dir
        })
        .clone()
}

/// 从指定路径读取调色板文本文件。
pub fn palette_read_from_path(path: &str) -> Result<String, String> {
    let p = std::path::Path::new(path);
    let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    if meta.len() > 1024 * 1024 {
        return Err("palette file too large".into());
    }
    std::fs::read_to_string(p).map_err(|e| e.to_string())
}

/// 将调色板文本原子写入指定路径。
pub fn palette_write_to_path(path: &str, text: &str) -> Result<(), String> {
    cloud_pxl_core::atomic_write(std::path::Path::new(path), text.as_bytes())
}
