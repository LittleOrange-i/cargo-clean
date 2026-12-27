//! Rust 项目扫描：从根目录列表递归发现 Cargo.toml，归并 workspace，统计 target 占用
//!
//! 归并规则（避免 workspace 场景重复统计，例如 Tauri 项目根 + src-tauri 双 manifest）：
//! - 含 [workspace] 段的 manifest 是 workspace 根，target 归它所有
//! - 位于某 workspace 根之下、且自身通过 package.workspace 继承的子包，并入该 workspace
//! - 之外的独立 manifest 各自成项目
//!   遍历时剪枝 target/、node_modules/、.git/ 等，避免走进巨型构建产物

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::models::{ProfileInfo, ProjectInfo};
use crate::scanner::walker::{child_dirs, dir_stats};

/// 遍历时跳过的目录名（既是加速，也避免误入依赖巨树）
const PRUNE_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    ".hg",
    ".svn",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    "dist",
    "build",
    "out",
    ".idea",
    ".vscode",
];

/// 一份被发现的 manifest 的解析摘要
#[derive(Debug, Clone)]
struct Manifest {
    /// manifest 所在目录
    dir: PathBuf,
    /// 是否含 [workspace] 段（即 workspace 根）
    is_workspace_root: bool,
    /// package.workspace = { path = ".." } 指向的父 workspace（相对本 manifest 目录）
    parent_workspace: Option<PathBuf>,
}

/// 解析 Cargo.toml 判断 workspace 属性（用 toml 解析而非文本匹配，避免注释误判）
fn parse_manifest(path: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(path).ok()?;
    // 注意：解析完整文档必须用 toml::Table（根表）；
    // toml::Value::from_str 只接受单个值表达式，遇 [section] 头会报错
    let doc: toml::Table = text.parse().ok()?;
    let dir = path.parent()?.to_path_buf();
    let is_workspace_root = doc.get("workspace").is_some();
    let parent_workspace = doc
        .get("package")
        .and_then(|p| p.get("workspace"))
        .and_then(|w| w.as_str())
        .map(|rel| normalize_join(&dir, rel));
    Some(Manifest {
        dir,
        is_workspace_root,
        parent_workspace,
    })
}

/// 拼接相对路径并清理 `..` / `.` 段，得到规范的父 workspace 路径
fn normalize_join(base: &Path, rel: &str) -> PathBuf {
    
    dunce::canonicalize(base.join(rel)).unwrap_or_else(|_| base.join(rel))
}

/// 从单个根目录向下找所有 Cargo.toml（已剪枝）。
/// seen_dirs 跨根共享：同一目录的 manifest 只入列一次
fn find_manifests(
    root: &Path,
    sink: &mut Vec<Manifest>,
    seen_dirs: &mut std::collections::HashSet<PathBuf>,
    progress: &(dyn Fn() + Sync),
) {
    let mut it = walkdir::WalkDir::new(root)
        .follow_links(false)
        .max_depth(12)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true; // 根自身不剪枝
            }
            let name = e.file_name().to_string_lossy();
            !PRUNE_DIRS.contains(&name.as_ref())
        });
    loop {
        match it.next() {
            Some(Ok(entry)) => {
                if entry.file_type().is_file()
                    && entry.file_name().eq_ignore_ascii_case("Cargo.toml")
                    && let Some(m) = parse_manifest(entry.path())
                {
                    // 目录级去重：多个扫描根重叠时同一 manifest 只保留一份
                    if seen_dirs.insert(m.dir.clone()) {
                        sink.push(m);
                        progress(); // 每发现一个 manifest 通知一次 UI
                    }
                }
            }
            Some(Err(_)) => continue, // 不可读的目录直接跳过
            None => break,
        }
    }
}

/// 判断 child 是否在 ancestor 目录之下（含自身）
fn is_under(child: &Path, ancestor: &Path) -> bool {
    child.starts_with(ancestor)
}

/// 主入口：扫描根目录列表，返回归并后的项目列表（按 target_size 降序）。
/// progress 回调用于向 UI 推送进度事件（发现 manifest / 统计项目时触发）
pub fn scan_projects(roots: &[PathBuf], progress: &(dyn Fn() + Sync)) -> Vec<ProjectInfo> {
    // 第零步：根目录规范化 —— 规范化路径、去重、剔除嵌套根。
    // 例如同时配置了 Desktop 与 Desktop\Github 时只保留 Desktop（外层覆盖内层），
    // 否则同一项目会被两个根各扫一遍，产生重复条目
    let mut clean_roots: Vec<PathBuf> = Vec::new();
    for r in roots {
        let canon = dunce::canonicalize(r).unwrap_or_else(|_| r.clone());
        let dir = dunce::simplified(&canon).to_path_buf();
        // 新根已被现有根覆盖 → 跳过
        if clean_roots.iter().any(|x| is_under(&dir, x)) {
            continue;
        }
        // 新根是现有根的祖先 → 移除被覆盖的现有根
        clean_roots.retain(|x| !is_under(x, &dir));
        clean_roots.push(dir);
    }

    // 第一步：收集全部 manifest（按所在目录去重，防止同一 manifest 重复入列）
    let mut manifests: Vec<Manifest> = Vec::new();
    let mut seen_dirs: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for root in &clean_roots {
        if root.is_dir() {
            find_manifests(root, &mut manifests, &mut seen_dirs, progress);
        }
    }

    // 第二步：workspace 归并
    // key = workspace 根目录；value = 成员 manifest 数（含根自身）
    let mut workspaces: BTreeMap<PathBuf, usize> = BTreeMap::new();
    let mut standalone: Vec<Manifest> = Vec::new();

    for m in &manifests {
        if m.is_workspace_root {
            *workspaces.entry(dunce::simplified(&m.dir).to_path_buf()).or_insert(0) += 1;
        }
    }
    for m in manifests {
        if m.is_workspace_root {
            continue;
        }
        // 情况一：显式声明了父 workspace（package.workspace = { path = ".." }）
        if let Some(parent) = &m.parent_workspace {
            let parent = dunce::simplified(parent).to_path_buf();
            if let Some(cnt) = workspaces.get_mut(&parent) {
                *cnt += 1;
                continue; // 已并入父 workspace
            }
            // 父 workspace 不在扫描集内（例如扫描根切在子目录）：
            // 该包的 target 实际在父 workspace 根，本地无 target，跳过统计
            continue;
        }
        // 情况二：未显式声明，但物理上位于某个已发现 workspace 之下（Cargo 的目录查找规则会向上找 workspace）
        let dir = dunce::simplified(&m.dir).to_path_buf();
        // 先 clone 命中的 workspace 根，避免遍历时同时可变借用
        let hit = workspaces
            .keys()
            .find(|ws_root| *ws_root != &dir && is_under(&dir, ws_root))
            .cloned();
        if let Some(ws_root) = hit {
            *workspaces.get_mut(&ws_root).unwrap() += 1;
        } else {
            standalone.push(m);
        }
    }

    // 第三步：项目列表 = workspace 根 + 独立包
    // display_name：相对扫描根的路径（如 "HGhub-1/src-tauri"），
    // 比 file_name（会得到一堆同名的 "src-tauri"）辨识度高得多
    let mut project_roots: Vec<(PathBuf, bool, usize, String)> = Vec::new();
    for (dir, members) in workspaces {
        let name = display_name(&dir, &clean_roots);
        project_roots.push((dir, true, members.max(1), name));
    }
    for m in standalone {
        let dir = dunce::simplified(&m.dir).to_path_buf();
        let name = display_name(&dir, &clean_roots);
        project_roots.push((dir, false, 1usize, name));
    }

    // 第四步：rayon 并行统计每个项目的 target
    use rayon::prelude::*;
    let projects: Vec<ProjectInfo> = project_roots
        .par_iter()
        .map(|(root, is_ws, members, name)| {
            progress(); // 每开始统计一个项目通知一次 UI
            measure_project(root, *is_ws, *members, name)
        })
        .collect();

    // 按 target_size 降序排列，无 target 的沉底
    let mut sorted = projects;
    sorted.sort_by_key(|p| std::cmp::Reverse(p.target_size)); // 降序：大项目在前
    sorted
}

/// 生成项目显示名：优先用相对扫描根的路径（正斜杠分隔），否则退回目录名。
/// 例：根 = Desktop\Github，项目 = Desktop\Github\HGhub-1\src-tauri → "HGhub-1/src-tauri"
fn display_name(root: &Path, scan_roots: &[PathBuf]) -> String {
    for base in scan_roots {
        if let Ok(rel) = root.strip_prefix(base) {
            let s = rel.to_string_lossy().replace('\\', "/");
            if !s.is_empty() {
                return s;
            }
        }
    }
    // 不在任何扫描根之下（理论上不会发生）：退回目录名
    root.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string())
}

/// 统计单个项目的 target 占用
fn measure_project(root: &Path, is_workspace: bool, member_count: usize, name: &str) -> ProjectInfo {
    let target = root.join("target");
    let target_path = dunce::simplified(&target).display().to_string();

    // target 下的直接子目录视为 profile（debug / release / 三元组 / doc 等）
    let mut profiles: Vec<ProfileInfo> = child_dirs(&target)
        .into_iter()
        .map(|name| {
            let pdir = target.join(&name);
            let st = dir_stats(&pdir);
            ProfileInfo {
                name,
                path: dunce::simplified(&pdir).display().to_string(),
                size_bytes: st.size,
                last_modified: st.newest_mtime,
            }
        })
        .filter(|p| p.size_bytes > 0)
        .collect();

    // target 根下的散文件（.rustc_info.json、CACHEDIR.TAG 等）计入总量
    let profiles_total: u64 = profiles.iter().map(|p| p.size_bytes).sum();
    let whole = dir_stats(&target);
    let loose_files = whole.size.saturating_sub(profiles_total);

    // 空但存在的 target 目录也要保留条目吗？无意义，size>0 过滤已处理。
    // 把散文件并入一个虚拟 profile，保证前端图表守恒
    if loose_files > 0 {
        let existing = profiles
            .iter()
            .position(|p| p.name == "(散文件)");
        if let Some(i) = existing {
            profiles[i].size_bytes += loose_files;
        } else {
            profiles.push(ProfileInfo {
                name: "(散文件)".to_string(),
                path: target_path.clone(),
                size_bytes: loose_files,
                last_modified: whole.newest_mtime,
            });
        }
    }
    profiles.sort_by_key(|p| std::cmp::Reverse(p.size_bytes)); // 降序：大 profile 在前

    let last_build = whole.newest_mtime;
    ProjectInfo {
        root: dunce::simplified(root).display().to_string(),
        name: name.to_string(),
        target_path,
        target_size: whole.size,
        profiles,
        last_build,
        is_workspace,
        member_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// 造一个带 target 的项目 fixture
    fn make_project(base: &Path, name: &str, files: &[(&str, usize)]) -> PathBuf {
        let root = base.join(name);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        for (sub, size) in files {
            let dir = root.join("target").join(sub);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("artifact.bin"), vec![0u8; *size]).unwrap();
        }
        root
    }

    #[test]
    fn 独立项目被完整统计() {
        let tmp = tempfile::tempdir().unwrap();
        make_project(tmp.path(), "proj-a", &[("debug", 1000), ("release", 500)]);
        make_project(tmp.path(), "proj-b", &[("debug", 300)]);

        let projects = scan_projects(&[tmp.path().to_path_buf()], &|| {});
        assert_eq!(projects.len(), 2);
        // 按 target_size 降序
        assert_eq!(projects[0].name, "proj-a");
        assert_eq!(projects[0].target_size, 1500);
        assert_eq!(projects[0].profiles.len(), 2);
        assert_eq!(projects[1].target_size, 300);
        assert!(projects[0].last_build.is_some());
    }

    #[test]
    fn workspace子包归并不重复统计() {
        let tmp = tempfile::tempdir().unwrap();
        // workspace 根
        let ws = tmp.path().join("my-ws");
        fs::create_dir_all(&ws).unwrap();
        fs::write(
            ws.join("Cargo.toml"),
            "[workspace]\nmembers = [\"src-tauri\"]\n",
        )
        .unwrap();
        fs::create_dir_all(ws.join("target").join("debug")).unwrap();
        fs::write(ws.join("target/debug/a.bin"), vec![0u8; 2000]).unwrap();
        // 子包（Tauri 式 src-tauri 双 manifest）
        let sub = ws.join("src-tauri");
        fs::create_dir_all(&sub).unwrap();
        fs::write(
            sub.join("Cargo.toml"),
            "[package]\nname = \"app\"\nworkspace = \"..\"\n",
        )
        .unwrap();

        let projects = scan_projects(&[tmp.path().to_path_buf()], &|| {});
        // 子包并入 workspace，只剩 1 个项目
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "my-ws");
        assert!(projects[0].is_workspace);
        assert_eq!(projects[0].member_count, 2);
        assert_eq!(projects[0].target_size, 2000);
    }

    #[test]
    fn 子包物理位于workspace下即归并() {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().join("ws2");
        fs::create_dir_all(&ws).unwrap();
        fs::write(ws.join("Cargo.toml"), "[workspace]\n").unwrap();
        // 子包没写 package.workspace，但物理上在 ws2 下
        let sub = ws.join("crate-x");
        fs::create_dir_all(&sub).unwrap();
        fs::write(
            sub.join("Cargo.toml"),
            "[package]\nname = \"cx\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::create_dir_all(ws.join("target").join("debug")).unwrap();
        fs::write(ws.join("target/debug/x.bin"), vec![0u8; 777]).unwrap();

        let projects = scan_projects(&[tmp.path().to_path_buf()], &|| {});
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].member_count, 2);
        assert_eq!(projects[0].target_size, 777);
    }

    #[test]
    fn 遍历会剪枝node_modules与git() {
        let tmp = tempfile::tempdir().unwrap();
        make_project(tmp.path(), "real", &[("debug", 100)]);
        // node_modules 里放一个伪造 manifest，不应被发现
        let fake = tmp.path().join("real/node_modules/pkg");
        fs::create_dir_all(&fake).unwrap();
        fs::write(fake.join("Cargo.toml"), "[package]\n").unwrap();

        let projects = scan_projects(&[tmp.path().to_path_buf()], &|| {});
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "real");
    }

    #[test]
    fn 嵌套扫描根不产生重复条目() {
        let tmp = tempfile::tempdir().unwrap();
        // 结构：outer/proj-a（独立包）与 outer/inner/proj-b
        make_project(tmp.path(), "outer", &[("debug", 100)]);
        let inner = tmp.path().join("outer/inner");
        fs::create_dir_all(&inner).unwrap();
        make_project(&inner, "proj-b", &[("debug", 200)]);
        // 修正 make_project 的路径前缀：make_project(base, name) 在 base 下建 name
        // 上面调用在 inner 下建了 inner/proj-b

        // 根列表同时含外层与嵌套的内层 → 内层应被剔除，同一项目只出现一次
        let outer = tmp.path().join("outer");
        let nested = outer.join("inner");
        let projects = scan_projects(&[outer.clone(), nested], &|| {});
        let names: Vec<&str> = projects.iter().map(|p| p.name.as_str()).collect();
        let mut sorted_names = names.clone();
        sorted_names.sort();
        sorted_names.dedup();
        assert_eq!(names.len(), sorted_names.len(), "存在重复条目: {:?}", names);
        assert_eq!(projects.len(), 2, "外层根覆盖内层后应发现 2 个项目");
    }

    #[test]
    fn 相同根重复传入只扫一次() {
        let tmp = tempfile::tempdir().unwrap();
        make_project(tmp.path(), "solo", &[("debug", 500)]);
        // 同一根传两次（规范化为同一路径后应去重）
        let root = tmp.path().to_path_buf();
        let projects = scan_projects(&[root.clone(), root], &|| {});
        assert_eq!(projects.len(), 1, "重复根导致重复统计");
        assert_eq!(projects[0].target_size, 500);
    }

    #[test]
    fn 项目名用相对扫描根路径() {
        let tmp = tempfile::tempdir().unwrap();
        // Tauri 式结构：MyApp/src-tauri（含 [workspace] 以免成员并入逻辑干扰，这里只看命名）
        let app = tmp.path().join("MyApp/src-tauri");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("Cargo.toml"), "[package]\nname = \"app\"\n").unwrap();

        let projects = scan_projects(&[tmp.path().to_path_buf()], &|| {});
        assert_eq!(projects.len(), 1);
        // 名字是相对扫描根的路径而非孤零零的 "src-tauri"
        assert_eq!(projects[0].name, "MyApp/src-tauri");
    }
}
