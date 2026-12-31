# scenariogeneration

[English](README.md) | 简体中文

`scenariogeneration` 是一个用于创建、解析、校验和格式化 OpenSCENARIO 与
OpenDRIVE 内容的纯 Rust 引擎。一套共享核心同时提供 Rust、Python、C/C++、CLI
和 Agent 接口。构建和运行原生引擎都不依赖 Python 运行时。

## 能力

- OpenSCENARIO 1.0、1.1、1.2、1.3.1、1.4 模型与 XML 编解码
- OpenDRIVE 1.8、1.9 道路、车道、路口、对象、信号和纵断面
- ScenarioGenerator 兼容能力
- 稳定的 XML 顺序、格式化、解析和内置 XSD 校验
- 保留既有 Python API 行为的版本规则、警告和错误
- Rust、Python、C、C++ 原生接口
- 用于校验、检查、格式化和道路生成的确定性 CLI
- 可安装的 Agent Skill，提供 CLI 和库 API 使用指引

发布的 Python wheel、CLI 归档和 C ABI 库都是按操作系统和 CPU 架构构建的
原生产物。Python wheel 只包含编译后的扩展和分发元数据，不包含 Python
实现文件，也不依赖外部 XSD 文件。

## 接口

| 调用方 | 入口 | 交付形式 |
| --- | --- | --- |
| Rust | `sg-engine` crate | Rust 原生 API |
| Python | `scenariogeneration` 模块 | `cp39-abi3` 原生 wheel |
| C | `sg-ffi` 动态库与 `sg/sg.h` | 稳定 C ABI v1.4 |
| C++ | `sg/sg.hpp` RAII 封装 | 基于 C ABI 的纯头文件封装 |
| CLI / CI | `scenariogeneration` 可执行文件 | 平台归档或本地 Cargo 构建 |
| Agent | `skills/scenariogeneration/` | CLI 安装器或独立 Skill 归档 |

## 安装

### Python

安装与操作系统和架构匹配的 wheel：

```powershell
uv pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
# 或
pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

支持的 wheel tag 为 `win_amd64`、`manylinux_2_35_x86_64`、
`manylinux_2_35_aarch64` 和 `macosx_11_0_arm64`。Python 版本要求为 3.9
及以上。

### CLI

从 GitHub Release 下载对应平台的归档，解压后将 `bin/` 目录加入 `PATH`。

从源码构建：

```powershell
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-cli
```

### C 和 C++

解压对应平台的 FFI 归档并使用：

- C11 使用 `include/sg/sg.h`
- C++17 使用 `include/sg/sg.hpp`
- 平台动态库位于 `lib/`

公开 C ABI 版本为 `1.4`。

### Rust

使用发布的 `sg-engine-1.0.0.crate`，或者直接依赖当前仓库中的 crate：

```toml
[dependencies]
sg-engine = { path = "rust/crates/sg-engine" }
```

## 快速开始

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

CLI 退出码：

- `0`：成功
- `1`：Schema 或版本不合法，或格式化结果有差异
- `2`：I/O、参数、XML 解析或引擎致命错误

### Python

```python
from scenariogeneration import xodr

road = xodr.create_road(xodr.Line(100.0), 1, 1, 1)
network = xodr.OpenDrive("demo")
network.add_road(road)
network.adjust_roads_and_lanes()
network.write_xml("demo.xodr")
```

`xosc` 模块提供 OpenSCENARIO 模型和读取器。`write_xml()` 默认输出带 XML
声明、具有缩进格式的文档。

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

### Agent Skill

安装 CLI 后安装内置 Skill：

```powershell
scenariogeneration skill install --agent codex
```

可按需使用 `--agent claude`、`--agent all`、`--dest <DIR>` 或 `--force`。
没有安装 CLI 的环境可以使用独立的 Skill 归档。

## 开发

环境要求：

- 当前稳定版 Rust 工具链
- 用于 Python 测试和质量检查的 Python 3.12
- uv

运行全部 Rust 检查：

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked
```

创建 uv 管理的 Python 环境并运行 Python 与发布脚本检查：

```powershell
uv sync --locked --group quality --group test --python 3.12
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v

cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python `
  rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

Python 质量检查和兼容测试依赖声明在 `pyproject.toml` 的 dependency groups
中，并由 `uv.lock` 锁定。

Python 兼容测试包含 1918 个从历史 Python 实现迁移的行为用例。它只针对编译后的
Rust 扩展运行，用于验证 Python API、XML 输出、警告、错误、解析、生成和校验
行为。

## 仓库结构

- `rust/crates/sg-engine/`：共享引擎和内置 XSD Schema
- `rust/crates/sg-cli/`：CLI、集成测试和功能测试
- `rust/bindings/sg-python/`：PyO3 模块和 Python 兼容测试
- `rust/bindings/sg-ffi/`：C ABI v1.4 与 C/C++ 头文件
- `rust/scripts/`：发布归档和 CLI smoke 脚本
- `skills/scenariogeneration/`：Agent Skill、参考文档和评测素材

## 发布

唯一产品版本定义在 `rust/Cargo.toml`，Python 元数据由 Maturin 动态读取，
`Cargo.lock` 与之保持同步。

推送 `v*` tag，或手动执行发布工作流并设置 `publish_release=true`，会构建：

- 各平台原生 Python wheel
- CLI 归档
- C/C++ FFI 归档
- 独立 Agent Skill 归档
- `sg-engine` 源码 crate
- `SHA256SUMS`

发布工作流会将这些文件上传到对应的 GitHub Release。普通分支推送和 Pull
Request 只执行验证，不构建或上传发布产物。

## 文档

- [发布与安装](rust/RELEASE.md)
- [架构设计](rust/ARCHITECTURE.md)
- [测试与回归策略](rust/TESTING.md)
- [架构决策](rust/DECISIONS.md)
- [迁移记录](rust/MAP.md)
- [跨平台验证](rust/CROSS_PLATFORM.md)
- [交付与验收清单](rust/HANDOFF.md)
- [Agent Skill](skills/scenariogeneration/SKILL.md)

## 许可证

项目使用 MPL-2.0 许可证，详见 [LICENSE](LICENSE)。
