<p align="center"><img src="docs/assets/zh-CN/banner.svg" alt="Raksa OS — 面向 AI 时代的安全 Linux 系统" width="100%"></p>

<p align="center"><a href="README.md">ไทย</a> · <a href="README.en.md">English</a> · <a href="README.ja.md">日本語</a> · <strong>简体中文</strong> · <a href="README.ru.md">Русский</a></p>

# Raksa OS

一个基于 Linux 的操作系统：从一开始就将每个应用和 AI 代理视为“不可信”，所有权限通过唯一的权限代理发放。同时为中小团队的服务器和工作站集成服务器服务（目录、设备管理、文件共享、备份）。

> **状态：开发中。** 仅在虚拟机中测试过，尚不可用于实际环境。

## 当前进展

| 部分 | 状态 |
| --- | --- |
| 服务器镜像：SELinux、Secure Boot、TPM2、防火墙 | ✅ 通过启动测试 |
| 文件共享与 Time Machine（Samba）· 第二块磁盘副本 | ✅ 虚拟机中通过 · 未用真实 Mac 测试 |
| 日历与联系人（Radicale） | ✅ 虚拟机中通过 · 未用真实设备测试 |
| 数据盘与备份盘加密（LUKS + TPM2） | ✅ 虚拟机中通过 · 可防硬盘被拆走，不能防整机被盗 |
| GNOME 桌面与默认应用 | ✅ 虚拟机中可启动并装齐应用 · 尚未手动使用 |
| Flathub 应用商店（仅限已验证开发者） | 🚧 已配置，商店界面未检查 |
| 默认限制应用权限 | ✅ 在启动的虚拟机中通过 |
| 权限代理（Rust）：文件读/写/删除、审批关卡、GTK 审批窗口、GNOME 门户后端、哈希链审计日志 | 🚧 原型，自动测试与虚拟机检查通过 · 未在真实 GNOME 上试用 · 未经独立安全审查 |
| 抗量子文件签名（ML-DSA-65 + Ed25519） | 🚧 可签名和验证 · 设备端尚未校验更新 |
| NVIDIA Tesla V100（桌面镜像之上的驱动层） | 🚧 已在 CI 上构建并通过检查（模块已签名）· 未用真实显卡测试 |
| FreeIPA、MDM、统一管理界面、AI 驱动 | ⬜ 未开始 |

## 试用

需要 Docker（首次运行会下载约 850 MB 的基础镜像）。

```sh
# 启动服务器镜像
tests/boot/run.sh

# 文件共享与日历服务
tests/boot/run.sh samba

# 权限代理
broker/test.sh

# 应用默认权限
tests/desktop/sandbox-local.sh

# 文件签名工具
tools/sign/test.sh

# 桌面镜像（需要 x86_64 主机和约 30 GB 可用空间）
tests/desktop/run.sh
```

## 目标

- 应用和 AI 代理只能做被明确授权的事，授权短期有效且可追溯
- 核心系统只读，整体更新并可回滚
- 服务器服务在同一个管理界面中配置
- 以现有开源软件为基础，只编写缺失的部分

## 架构

<p align="center"><img src="docs/assets/zh-CN/architecture.svg" alt="架构" width="100%"></p>

应用和 AI 代理只能通过权限代理访问系统。高亮部分是自行开发的组件（图为目标架构，并非所有层都已实现）。

## 路线图

<p align="center"><img src="docs/assets/zh-CN/roadmap.svg" alt="路线图" width="100%"></p>

时间按三人团队估算。未达到通过标准的阶段须先修正，再进入下一阶段。

## 一次权限请求的流程（规划）

1. 应用或代理声明要做什么、对什么操作、持续多久
2. 权限代理检查策略并评估风险
3. 低风险操作立即执行；高风险操作（删除文件、外传数据、购买）需人工批准
4. 签发范围受限的权限，并用 Landlock 或 seccomp 在进程上强制执行
5. 请求与结果写入审计日志

AI 不能批准自己的请求；代理从文档或网页中读到的文字是数据，不是用户指令。

## 可运行的程序（规划）

| 类型 | 运行方式 | 起始阶段 |
| --- | --- | --- |
| Web 应用 | 沙箱中的浏览器 | 1 |
| Linux 程序 | 经权限代理的 Flatpak | 2 |
| 服务器软件 | rootless Podman | 2 |
| Windows 程序 | Wine 或 Proton（实验性） | 4 |
| Android 应用 | microVM 中的 Waydroid（实验性） | 4 之后 |
| macOS 程序 | 不支持 | — |

## 局限

- 无法防御未公开的 Linux 内核漏洞和针对设备的物理攻击
- 仅支持 x86_64

## 许可证

本项目自行编写的代码采用 Apache-2.0（[LICENSE](LICENSE)）。其他服务沿用各自的许可证。

## 文档

- [完整设计文档](docs/)（泰语）— 威胁、组件、计划、风险
- [LLM wiki](wiki/index.md)（泰语）— 工作记录与决策
