# scenariogeneration

[English](README.md) | 简体中文

# 1. 概述

`scenariogeneration` 是一个纯 Rust 的 OpenSCENARIO 与 OpenDRIVE 引擎，用于创建、
解析、校验、格式化和编排交通场景与道路网络。一套共享 Rust 核心同时提供 Rust、
Python、C、C++ 原生接口、确定性 CLI 和可安装的 Agent Skill。

原生引擎运行时不依赖 Python。Python 分发物是编译后的 PyO3 扩展，用于保留既有
Python API 和行为兼容性。

主要能力：

- OpenSCENARIO 1.0、1.1、1.2、1.3.1、1.4 模型与 XML 编解码
- OpenDRIVE 1.8、1.9 道路、车道、路口、对象、信号和纵断面
- ScenarioGenerator 兼容能力
- 稳定的 XML 顺序、格式化、解析和内置 XSD 校验
- 版本感知的警告与错误
- Rust、Python、C、C++、CLI 和 Agent 接口
- Windows x86_64、Linux x86_64、Linux ARM64、macOS arm64 原生发布产物

# 2. 整体架构

```text
Python 调用方 ── PyO3 ──┐
Rust 调用方 ─── 原生 ───┼──> sg-engine ──> OpenSCENARIO / OpenDRIVE
C/C++ 调用方 ── C ABI ──┤                   模型、XML、XSD 校验
CLI / Agent ──── CLI ───┘                   ScenarioGenerator、格式化
```

引擎按以下层次组织：

| 层次 | 位置 | 职责 |
| --- | --- | --- |
| 核心引擎 | `rust/crates/sg-engine/` | 领域模型、XML 编解码、校验、格式化和 ScenarioGenerator |
| Python 绑定 | `rust/bindings/sg-python/` | PyO3 扩展和行为兼容测试 |
| C ABI | `rust/bindings/sg-ffi/` | 稳定 C ABI v1.4 和纯头文件 C++ RAII 封装 |
| CLI | `rust/crates/sg-cli/` | 校验、检查、格式化、道路生成和 Skill 安装 |
| Agent 指引 | `skills/scenariogeneration/` | Agent Skill 以及 CLI/库参考文档 |
| 发布工具 | `rust/scripts/` | 平台归档、校验和、发布 CLI smoke 测试 |

发布的 Python wheel 只包含编译后的扩展和分发元数据，不包含 Python 实现文件，
也不依赖外部 XSD 文件。

# 3. 入门指南

## 3.1 目录结构

```text
.
├── .github/workflows/          CI 验证和发布工作流
├── rust/
│   ├── crates/
│   │   ├── sg-engine/          共享纯 Rust 引擎和内置 XSD Schema
│   │   └── sg-cli/             CLI、集成测试和功能测试
│   ├── bindings/
│   │   ├── sg-python/          PyO3 扩展和兼容回归测试
│   │   └── sg-ffi/             稳定 C ABI v1.4 与公开 C/C++ 头文件
│   ├── scripts/                发布归档和 smoke 测试脚本
│   └── *.md                    架构、测试、发布和验收文档
├── skills/scenariogeneration/  Agent Skill、参考文档和评测素材
├── pyproject.toml              Maturin 元数据与 Ruff/ty/uv 配置
├── uv.lock                     锁定的 Python 质量和测试依赖
├── AGENTS.md                   自动化 Agent 和贡献者开发指南
├── README.md                   英文文档
└── README_CN.md                中文文档
```

## 3.2 环境准备

通用要求：

- Git
- 当前稳定版 Rust 工具链
- 用于测试、质量检查和 wheel 构建的 Python 3.12
- uv
- 构建或测试 C ABI 头文件时使用的 C11/C++17 编译器

在仓库根目录创建锁定的 Python 环境：

```powershell
uv sync --locked --group quality --group test --python 3.12
```

`quality` group 提供 pytest、Ruff 和 ty；`test` group 提供 pytest 和兼容测试
依赖。两者都声明在 `pyproject.toml` 中，并由 `uv.lock` 锁定。

## 3.3 Windows 应用程序开发

### 3.3.1 Rust 核心、CLI 和 C ABI

检查环境：

```powershell
rustc --version
cargo --version
uv --version
```

格式检查与 Rust 工作区测试：

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked
```

构建 release CLI 和 C ABI 动态库：

```powershell
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-cli
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-ffi
```

产物位于 `rust/target/dist`：

- `scenariogeneration.exe`
- `sg_ffi.dll` 和 `sg_ffi.dll.lib`

打包并验证独立 Rust crate：

```powershell
cargo package --manifest-path rust/Cargo.toml -p sg-engine --locked
```

### 3.3.2 Python 原生扩展

构建兼容测试使用的开发扩展：

```powershell
uv sync --locked --group quality --group test --python 3.12
cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

运行 Python 质量检查：

```powershell
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v
```

构建 release wheel：

```powershell
uv run --isolated --no-project --python 3.12 `
  --with maturin==1.17.3 `
  maturin build --profile dist --locked --out dist
```

预期 wheel 名称：

```text
scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

## 3.4 Linux 和 macOS 应用程序开发

### 3.4.1 Rust 核心、CLI 和 C ABI

使用与 Windows 相同的 Rust 检查与构建命令：

```bash
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked

cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-cli
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-ffi
cargo package --manifest-path rust/Cargo.toml -p sg-engine --locked
```

`rust/target/dist` 下的产物：

- Linux：`scenariogeneration`、`libsg_ffi.so`
- macOS：`scenariogeneration`、`libsg_ffi.dylib`

支持的发布目标为 Linux x86_64、Linux ARM64 和 macOS arm64。没有原生 Linux
主机时，可以使用 WSL 验证 Linux x86_64。

### 3.4.2 Python 原生扩展

运行相同的 Python 环境准备：

```bash
uv sync --locked --group quality --group test --python 3.12
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check

cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

构建 release wheel：

```bash
uv run --isolated --no-project --python 3.12 \
  --with maturin==1.17.3 \
  maturin build --profile dist --locked --out dist
```

支持的 wheel tag：

- `manylinux_2_35_x86_64`
- `manylinux_2_35_aarch64`
- `macosx_11_0_arm64`

Linux wheel 要求 glibc 2.35 或更高版本；macOS wheel 要求 Apple Silicon 上的
macOS 11 或更高版本。

## 3.5 安装部署

### Python wheel

安装与目标平台匹配的 wheel：

```powershell
uv pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
# 或
pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

要求 Python 3.9 或更高版本。

### CLI 归档

从 GitHub Release 下载当前平台的归档，解压后将 `bin/` 目录加入 `PATH`。

### C/C++ FFI 归档

每个 FFI 归档包含：

```text
scenariogeneration-ffi-1.0.0-<platform>/
├── include/sg/sg.h
├── include/sg/sg.hpp
├── lib/
├── LICENSE
├── README.md
└── VERSION
```

### Rust crate

使用发布的 `sg-engine-1.0.0.crate`，或直接依赖仓库源码：

```toml
[dependencies]
sg-engine = { path = "rust/crates/sg-engine" }
```

### Agent Skill

通过 CLI 安装或更新 Skill：

```powershell
scenariogeneration skill install --agent codex
scenariogeneration skill install --agent claude
scenariogeneration skill install --agent all
scenariogeneration skill install --dest C:\path\to\scenariogeneration
scenariogeneration skill install --agent codex --force
```

发布包还提供独立的 `scenariogeneration-skill-1.0.0.zip` 和 `.tar.gz`，用于
没有安装 CLI 的环境。

## 3.6 使用操作

### CLI

```powershell
$scg = ".\rust\target\dist\scenariogeneration.exe"

& $scg xodr straight-road --name demo --id 1 --length 100 `
  --left-lanes 1 --right-lanes 1 --lane-width 3.0 `
  --output demo.xodr

& $scg validate demo.xodr --kind xodr --json
& $scg validate-many demo.xodr other.xosc --json
& $scg inspect demo.xodr --json
& $scg format demo.xodr --check
```

退出码：

- `0`：成功
- `1`：Schema 或版本不合法，或格式化结果有差异
- `2`：I/O、参数、XML 解析或引擎致命错误

多文件 CI 和 Agent 流程应使用 `validate-many`，因为它复用一个进程和已编译的
Schema 缓存。

### Python

```python
from scenariogeneration import xodr

road = xodr.create_road(xodr.Line(100.0), 1, 1, 1)
network = xodr.OpenDrive("demo")
network.add_road(road)
network.adjust_roads_and_lanes()
network.write_xml("demo.xodr")
```

`xosc` 模块提供 OpenSCENARIO 模型和读取器。`write_xml()` 默认输出带 XML 声明、
具有缩进格式的文档。

### Rust

```rust
use std::path::Path;

use sg_engine::xodr::{OpenDrive, create_straight_road};

fn main() -> Result<(), sg_engine::Error> {
    let mut network = OpenDrive::new("demo", "1", "9", None::<String>);
    network.add_road(create_straight_road(1, 100.0, -1, 1, 3.0))?;
    network.adjust_roads_and_lanes()?;
    network.write_xml(Some(Path::new("demo.xodr")), true, "UTF-8")
}
```

### C ABI

包含 `sg/sg.h` 后，以 UTF-8 缓冲区和长度调用解析/序列化接口；返回的字节和
handle 对象必须分别通过配套的 `sg_*_free` / `sg_*_release` 函数释放。

## 3.7 经验积累

仓库将工程决策和验证记录放在 Rust 工作区附近：

- [架构设计](rust/ARCHITECTURE.md)
- [架构决策](rust/DECISIONS.md)
- [迁移记录](rust/MAP.md)
- [测试和回归策略](rust/TESTING.md)
- [跨平台验证](rust/CROSS_PLATFORM.md)
- [交付与验收清单](rust/HANDOFF.md)
- [发布与安装](rust/RELEASE.md)

## 3.8 问题排查记录

| 现象 | 原因 | 处理方式 |
| --- | --- | --- |
| Release tag 检查版本不匹配 | `vX.Y.Z` 与 `[workspace.package].version` 不一致 | 修改 `rust/Cargo.toml` 中的单一版本，刷新 `rust/Cargo.lock`，使用匹配 tag |
| Python 无法导入开发扩展 | 尚未构建 PyO3 扩展 | 运行 `cargo build --manifest-path rust/Cargo.toml --locked -p sg-python` |
| Python 兼容测试缺少依赖 | uv 环境缺失或过期 | 运行 `uv sync --locked --group test --python 3.12` |
| Ruff 与 ty 包发生冲突 | 有人手工向项目环境安装了包 | 删除 `.venv`，重新执行 `uv sync --locked --group quality --python 3.12` |
| Linux wheel 无法安装 | glibc 过旧或 CPU 架构错误 | 使用匹配的 `manylinux_2_35_*` 及正确 x86_64/aarch64 wheel |
| macOS wheel 无法安装 | Intel Mac 或 macOS 低于 11 | 使用 arm64 macOS 11+ 环境或从源码构建 |
| XSD 校验意外失败 | 输入不符合所选标准或版本 | 运行 `scenariogeneration validate <file> --kind xosc/xodr --json` 查看 Schema/版本错误 |
| 切换平台后构建缓存异常 | target 中混入多平台产物 | 运行 `cargo clean --manifest-path rust/Cargo.toml` 后重新构建 |

更完整的历史问题分析见 `rust/DECISIONS.md`、`rust/CROSS_PLATFORM.md` 和
`rust/HANDOFF.md`。

# 4. 贡献

修改代码前请先阅读 [AGENTS.md](AGENTS.md)。其中定义了仓库不变量、必跑验证门禁、
Python 依赖策略、兼容测试规则，以及自动化开发 Agent 和人工贡献者的清理要求。

核心贡献规则：

- `rust/Cargo.toml` 是唯一产品版本源。
- 不重新引入 Python 运行时实现或 Python fallback。
- 保留 1918 项 Python 兼容语料作为行为 oracle。
- Python 工具和测试依赖声明在 `pyproject.toml` dependency groups 中，并由
  `uv.lock` 锁定。
- 合并前完成 Rust、Python、发布脚本和 wheel 验证。
- 行为、接口、打包方式或发布规则变化时同步更新相关文档。

普通推送和 Pull Request 只运行验证；只有推送 `v*` tag，或手动执行发布工作流并
设置 `publish_release=true`，才会构建发布产物。

# 5. 版权

项目使用 MPL-2.0 许可证。详见 [LICENSE](LICENSE)。
