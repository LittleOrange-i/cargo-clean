# Cargo 磁盘管家

Rust 项目 `target/` 与 `CARGO_HOME` 缓存的可视化清理工具。Tauri 2 + Vue 3 + ECharts，Windows / macOS / Linux。

## 功能

- **项目扫描**：递归发现所有 Rust 项目（识别 workspace 并归并，不重复统计），按 debug / release / 自定义 profile 拆分占用，记录最近构建时间
- **CARGO_HOME 分析**：registry 源码 / crate 包 / 索引、git 依赖缓存分类统计，标注可重建性
- **可视化**：占用构成环形图、项目 treemap（面积 = 大小）、排序筛选表格
- **两段式清理**：策略预设（保守 / 均衡 / 激进）或手动勾选 → dry-run 预览（明细 + 预估回收）→ 输入 `CONFIRM` 确认执行
- **安全边界**：执行前后端按最近扫描结果二次校验路径；`bin` / 配置 / 凭证永不入计划；被占用文件自动跳过
- **清理历史**：每次执行落盘 jsonl 日志，可回查

## 开发

```bash
npm install          # 安装前端依赖
npm run tauri dev    # 开发模式（热重载）
npm run tauri build  # 打包安装程序
```

后端测试：

```bash
cd src-tauri
cargo test                                             # 单元测试（fixture 模拟）
cargo test --test real_scan -- --ignored --nocapture   # 真实环境核对（本机数据）
```

## 策略预设

| 档位 | 项目 target | CARGO_HOME 缓存 |
| --- | --- | --- |
| 保守 | 30 天未构建的 debug | 不动 |
| 均衡 | 30 天未构建的整个 target | 60 天未用的缓存 |
| 激进 | 所有项目的 debug（不看时间） | 30 天未用的缓存 |

参数可在设置页调整；扫描根目录默认探测常见代码目录，可自行增删。
