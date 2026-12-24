# 前端模块迁移清单（parity）

> 自动生成：`pwsh native/scripts/gen-parity.ps1`。来源：`frontend/src/modules/*`（ts/tsx 行数）。
> Tier 定义见 `native/docs/NEXTGEN-MIGRATION-PLAN.md` §3/§4。

| 模块 | 文件数 | 行数 | 优先级 | native 状态 |
|---|---:|---:|---|---|
| `database` | 445 | 99461 | Tier 1 (P2) | [ ] |
| `terminal` | 212 | 35443 | Tier 1 (P2) | [ ] |
| `server` | 144 | 22928 | Tier 1 (P2) | [ ] |
| `workspace` | 65 | 9322 | Tier 1 (P2) | [ ] |
| `settings` | 1 | 2317 | Tier 1 (P2) | [ ] |
| `assistant` | 4 | 742 | Tier 1 (P2) | [ ] |
| `docker` | 88 | 16574 | Tier 2 (P3) | [ ] |
| `protocol` | 52 | 10616 | Tier 2 (P3) | [ ] |
| `files` | 39 | 10457 | Tier 2 (P3) | [ ] |
| `knowledge` | 42 | 7316 | Tier 2 (P3) | [ ] |
| `cloud` | 25 | 7103 | Tier 2 (P3) | [ ] |
| `tasks` | 11 | 3803 | Tier 2 (P3) | [ ] |
| `tags` | 7 | 1052 | Tier 2 (P3) | [ ] |
| `workflow` | 1 | 1045 | Tier 2 (P3) | [ ] |
| `importer` | 1 | 897 | Tier 2 (P3) | [ ] |
| `share` | 2 | 501 | Tier 2 (P3) | [ ] |
| `plugins` | 21 | 4150 | Tier 3 (P3 后段) | [ ] |
| `plugin-module` | 22 | 3524 | Tier 3 (P3 后段) | [ ] |
| `clientSync` | 31 | 3219 | Tier 3 (P3 后段) | [ ] |
| `studio` | 10 | 1529 | Tier 3 (P3 后段) | [ ] |
| `runtime` | 11 | 763 | Tier 3 (P3 后段) | [ ] |
| `ai-gateway` | 3 | 341 | Tier 3 (P3 后段) | [ ] |
| `teamSync` | 1 | 170 | Tier 3 (P3 后段) | [ ] |

合计：**23** 个模块，**1238** 个文件，**243273** 行。

