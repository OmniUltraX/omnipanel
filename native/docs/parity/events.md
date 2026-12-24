# 前端 App Event 迁移清单（parity）

> 自动生成：`pwsh native/scripts/gen-parity.ps1`。来源：`frontend/src/ipc/events.ts`。
> native 端对应物：`omnipanel-app-core` 的强类型 `AppEvent` + UiBridge（按帧合并）。

共 **34** 个事件常量。

| 常量 | 事件名 | native 状态 |
|---|---|---|
| `TERMINAL_OUTPUT` | `terminal-output` | [ ] |
| `TERMINAL_EVENT` | `terminal-event` | [ ] |
| `DOCKER_LOG` | `docker-log` | [ ] |
| `DOCKER_LOG_END` | `docker-log-end` | [ ] |
| `DOCKER_STATS` | `docker-stats` | [ ] |
| `DOCKER_STATS_END` | `docker-stats-end` | [ ] |
| `SSH_KEY_REBOUND` | `ssh-key-rebound` | [ ] |
| `SSH_POOL_SESSION` | `ssh-pool-session` | [ ] |
| `SSH_POOL_STATUS` | `ssh-pool-status` | [ ] |
| `SSH_SYSTEM_STATS` | `ssh-system-stats` | [ ] |
| `BG_TASK_UPDATE` | `bg-task-update` | [ ] |
| `BG_TASK_DB_EVENT` | `bg-task-db-event` | [ ] |
| `BG_TASK_SCHEMA_CACHE_EVENT` | `bg-task-schema-cache-event` | [ ] |
| `BG_TASK_MYSQL_EXPORT_EVENT` | `bg-task-mysql-export-event` | [ ] |
| `BG_TASK_KNOWLEDGE_EVENT` | `bg-task-knowledge-event` | [ ] |
| `FILE_INDEX_PROGRESS` | `file-index-progress` | [ ] |
| `FILES_TRANSFER_PROGRESS` | `files-transfer-progress` | [ ] |
| `ACTION_PROGRESS` | `action-progress` | [ ] |
| `SPACE_SYNC_PROGRESS` | `space-sync-progress` | [ ] |
| `TASK_OUTPUT` | `task-output` | [ ] |
| `TASK_STATUS` | `task-status` | [ ] |
| `WORKFLOW_EXECUTION_COMPLETE` | `workflow-execution-complete` | [ ] |
| `UPDATE_DOWNLOAD_COMPLETE` | `update-download-complete` | [ ] |
| `ASSISTANT_CHAT_INBOUND` | `assistant-chat-inbound` | [ ] |
| `ASSISTANT_CHAT_SET_MODEL` | `assistant-chat-set-model` | [ ] |
| `ASSISTANT_TERMINAL_OPEN_OR_FOCUS` | `assistant-terminal-open-or-focus` | [ ] |
| `TEAM_SHARE_INBOUND` | `team-share-inbound` | [ ] |
| `SYNC_KEY_RELAY_PENDING` | `sync-key-relay-pending` | [ ] |
| `SYNC_KEY_RELAY_CHANNEL` | `sync-key-relay-channel` | [ ] |
| `PLUGIN_CHANGED` | `plugin://changed` | [ ] |
| `PLUGIN_OFFICIAL_CATALOG_UPDATED` | `plugin://official-catalog-updated` | [ ] |
| `PLUGIN_DISCOVERY_CANCELLED` | `plugin://discovery-cancelled` | [ ] |
| `PLUGIN_CONFIRM_REQUEST` | `plugin://confirm-request` | [ ] |
| `RESOURCE_DEDUPE_APPLIED` | `resource-dedupe-applied` | [ ] |

