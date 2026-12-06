# 0.2.6.3 工作区审计

C 盘正式源码所在目录未设置 Git 仓库。修改前逐项比较 0.2.6.2 ZIP 的 101 个文件，新增、修改、缺失均为零。修改前记录 outputs 下 820 个历史文件的 SHA-256，以及三套旧环境的只读检查结果。开发写入 C 盘源码，构建、探针与证据使用 F:/Codex/Horizon-CSL/work/v0263。

stage.py 从当前 manifest 推导隔离路径，历史 0.2.5 专用工作流须显式选择。刷新时验证已有 staging 的同步清单，输出变更并在事务中写受管理源码；发生漂移报错。通用审计分别检查基线 ZIP、当前源码的差异清单、三个新 staging、旧 staging、独立目录、Horizon SDK 整树和 NCLR 归档。目标环境缺少工具会出现在 build_blockers，不能据隔离通过推断可构建。workspace-audit.json 包含本次路径、清单、增改缺失、SDK 树摘要及目标结果。

在权威源码目录运行 python build-targets/audit_workspace.py --workspace F:/Codex/Horizon-CSL/work/v0263 --baseline-version 0.2.6.2 --history-manifest F:/Codex/Horizon-CSL/work/v0263/manifests/history-before.json --sdk-reference F:/Codex/Horizon-CSL/work/v0262/targets/horizon/project/.horizon/sdk --output workspace-recheck.json。输出使用新文件名，避免覆盖已有报告。最终开发交付在当前 v0263/artifacts 下，旧 outputs 不参与本轮写入。
