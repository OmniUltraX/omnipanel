# Tauri 命令迁移清单（parity）

> 自动生成：`pwsh native/scripts/gen-parity.ps1`。不要手改勾选状态以外的内容。
> 规则：native 端把对应能力落到 `omnipanel-app-core` / 模块后，把 `- [ ]` 改成 `- [x]`；不再迁移的标 `~~name~~ (deprecated)`。

共 **789** 个命令，分布在 **96** 个命令文件。

## 汇总

| 命令文件 | 命令数 | 迁移进度 |
|---|---:|---|
| `agent_dev.rs` | 1 | 0 / 1 |
| `agent_prompt.rs` | 3 | 0 / 3 |
| `agent_source.rs` | 2 | 0 / 2 |
| `ai_chat.rs` | 11 | 0 / 11 |
| `ai_models.rs` | 4 | 0 / 4 |
| `ai.rs` | 7 | 0 / 7 |
| `app_module.rs` | 2 | 0 / 2 |
| `assistant_chat.rs` | 4 | 0 / 4 |
| `assistant_remote_cmd.rs` | 1 | 0 / 1 |
| `assistant.rs` | 2 | 0 / 2 |
| `auth.rs` | 30 | 0 / 30 |
| `bg_task.rs` | 18 | 0 / 18 |
| `builtin_tool.rs` | 5 | 0 / 5 |
| `client_sync_modules.rs` | 3 | 0 / 3 |
| `client_sync.rs` | 2 | 0 / 2 |
| `cloud/mod.rs` | 14 | 0 / 14 |
| `connection.rs` | 5 | 0 / 5 |
| `database.rs` | 76 | 0 / 76 |
| `db_danger.rs` | 3 | 0 / 3 |
| `db_mysql_export.rs` | 5 | 0 / 5 |
| `db_sql_exec_log.rs` | 7 | 0 / 7 |
| `db_sql_files.rs` | 2 | 0 / 2 |
| `db_sync_diff_cache.rs` | 1 | 0 / 1 |
| `db_tree_chart_files.rs` | 2 | 0 / 2 |
| `dbx_catalog.rs` | 3 | 0 / 3 |
| `debug.rs` | 1 | 0 / 1 |
| `docker/compose.rs` | 4 | 0 / 4 |
| `docker/connection.rs` | 11 | 0 / 11 |
| `docker/containers.rs` | 8 | 0 / 8 |
| `docker/exec.rs` | 6 | 0 / 6 |
| `docker/images.rs` | 12 | 0 / 12 |
| `docker/logs.rs` | 4 | 0 / 4 |
| `docker/networks.rs` | 7 | 0 / 7 |
| `docker/sidebar_cache.rs` | 4 | 0 / 4 |
| `docker/ssh_detect.rs` | 3 | 0 / 3 |
| `docker/swarm.rs` | 17 | 0 / 17 |
| `docker/volumes.rs` | 10 | 0 / 10 |
| `exec.rs` | 1 | 0 / 1 |
| `external.rs` | 3 | 0 / 3 |
| `file_index.rs` | 7 | 0 / 7 |
| `file_manager.rs` | 14 | 0 / 14 |
| `file_transfer/mod.rs` | 10 | 0 / 10 |
| `fileio.rs` | 1 | 0 / 1 |
| `grpc.rs` | 4 | 0 / 4 |
| `knowledge_source.rs` | 9 | 0 / 9 |
| `knowledge_vector.rs` | 8 | 0 / 8 |
| `knowledge.rs` | 15 | 0 / 15 |
| `local_file_log.rs` | 6 | 0 / 6 |
| `local_runtime.rs` | 8 | 0 / 8 |
| `local_space.rs` | 15 | 0 / 15 |
| `log.rs` | 2 | 0 / 2 |
| `marketplace.rs` | 12 | 0 / 12 |
| `mcp.rs` | 7 | 0 / 7 |
| `mesh.rs` | 7 | 0 / 7 |
| `module_window.rs` | 4 | 0 / 4 |
| `navicat.rs` | 2 | 0 / 2 |
| `official_catalog.rs` | 2 | 0 / 2 |
| `panel.rs` | 11 | 0 / 11 |
| `plugin_dev.rs` | 6 | 0 / 6 |
| `plugin_ensure.rs` | 1 | 0 / 1 |
| `plugin_studio.rs` | 9 | 0 / 9 |
| `plugin_submit.rs` | 5 | 0 / 5 |
| `plugin.rs` | 19 | 0 / 19 |
| `pool.rs` | 1 | 0 / 1 |
| `presence.rs` | 5 | 0 / 5 |
| `protocol.rs` | 54 | 0 / 54 |
| `providers/registry.rs` | 2 | 0 / 2 |
| `proxy.rs` | 2 | 0 / 2 |
| `quick_launcher.rs` | 6 | 0 / 6 |
| `resource_profile.rs` | 9 | 0 / 9 |
| `secrets_vault.rs` | 5 | 0 / 5 |
| `skills.rs` | 15 | 0 / 15 |
| `spring_boot_admin.rs` | 2 | 0 / 2 |
| `ssh_capabilities.rs` | 5 | 0 / 5 |
| `ssh.rs` | 62 | 0 / 62 |
| `storage_team.rs` | 1 | 0 / 1 |
| `sync_key_relay_inbox.rs` | 2 | 0 / 2 |
| `sync_master_key.rs` | 4 | 0 / 4 |
| `sync_pairing_crypto.rs` | 3 | 0 / 3 |
| `sync_team_key.rs` | 9 | 0 / 9 |
| `system_apps.rs` | 3 | 0 / 3 |
| `system.rs` | 5 | 0 / 5 |
| `tag.rs` | 15 | 0 / 15 |
| `task.rs` | 8 | 0 / 8 |
| `team_resource_copy.rs` | 1 | 0 / 1 |
| `team_share_inbox.rs` | 2 | 0 / 2 |
| `team_sync.rs` | 7 | 0 / 7 |
| `teams.rs` | 10 | 0 / 10 |
| `terminal_history.rs` | 6 | 0 / 6 |
| `terminal.rs` | 6 | 0 / 6 |
| `third_party_account.rs` | 3 | 0 / 3 |
| `todo.rs` | 9 | 0 / 9 |
| `updater.rs` | 2 | 0 / 2 |
| `web_search.rs` | 10 | 0 / 10 |
| `workflow.rs` | 8 | 0 / 8 |
| `workspace_window.rs` | 19 | 0 / 19 |

## 明细

### `agent_dev.rs` (1)

- [ ] `agent_dev_ensure_sidecars`

### `agent_prompt.rs` (3)

- [ ] `agent_prompt_list`
- [ ] `agent_prompt_save`
- [ ] `agent_prompt_reset`

### `agent_source.rs` (2)

- [ ] `agent_source_list`
- [ ] `agent_source_refresh`

### `ai_chat.rs` (11)

- [ ] `ai_chat_stream`
- [ ] `ai_chat_cancel`
- [ ] `ai_chat_tool_result`
- [ ] `ai_list_backends`
- [ ] `ai_list_sessions`
- [ ] `ai_list_session_traces`
- [ ] `builtin_tool_audit_list`
- [ ] `audit_log_recent`
- [ ] `audit_log_append`
- [ ] `ai_gateway_configure`
- [ ] `ai_services_probe`

### `ai_models.rs` (4)

- [ ] `ai_models_fetch_list`
- [ ] `ai_models_resolve_api_key`
- [ ] `ai_models_load`
- [ ] `ai_models_save`

### `ai.rs` (7)

- [ ] `ai_send_message`
- [ ] `ai_list_models`
- [ ] `ai_set_provider`
- [ ] `ai_list_providers`
- [ ] `ai_get_active`
- [ ] `ai_add_custom_provider`
- [ ] `ai_http_stream_post`

### `app_module.rs` (2)

- [ ] `app_module_list`
- [ ] `app_module_set_status`

### `assistant_chat.rs` (4)

- [ ] `assistant_chat_latest`
- [ ] `assistant_chat_fetch_object`
- [ ] `assistant_chat_inbox_start`
- [ ] `assistant_chat_inbox_stop`

### `assistant_remote_cmd.rs` (1)

- [ ] `assistant_terminal_cmd_reply`

### `assistant.rs` (2)

- [ ] `assistant_push_snapshot`
- [ ] `assistant_upload_oss_text`

### `auth.rs` (30)

- [ ] `auth_device_identity`
- [ ] `auth_list_devices`
- [ ] `auth_delete_device`
- [ ] `auth_get_me`
- [ ] `auth_update_profile`
- [ ] `auth_login_qrcode`
- [ ] `auth_public_qrcodes`
- [ ] `auth_presence`
- [ ] `auth_api_request`
- [ ] `auth_logout`
- [ ] `auth_login_wait`
- [ ] `auth_login_cancel_wait`
- [ ] `auth_login_email_send`
- [ ] `auth_login_email`
- [ ] `auth_login_github`
- [ ] `auth_login_github_cancel`
- [ ] `auth_account_links`
- [ ] `auth_link_wechat_qrcode`
- [ ] `auth_link_wechat_wait`
- [ ] `auth_link_wechat_cancel_wait`
- [ ] `auth_link_email_send`
- [ ] `auth_link_email`
- [ ] `auth_link_github`
- [ ] `auth_link_github_cancel`
- [ ] `auth_unlink_wechat`
- [ ] `auth_unlink_github`
- [ ] `auth_unlink_email`
- [ ] `auth_bindings_qrcode`
- [ ] `auth_bindings_wait`
- [ ] `auth_bindings_cancel_wait`

### `bg_task.rs` (18)

- [ ] `bg_task_list`
- [ ] `bg_task_history_list`
- [ ] `task_events_list`
- [ ] `bg_task_cancel`
- [ ] `bg_task_submit_db_data_sync`
- [ ] `bg_task_submit_db_schema_sync`
- [ ] `bg_task_submit_knowledge_vectorize`
- [ ] `bg_task_submit_ollama_install`
- [ ] `bg_task_submit_ollama_pull`
- [ ] `bg_task_submit_db_schema_cache_refresh`
- [ ] `bg_task_submit_db_data_sync_execute`
- [ ] `db_data_sync_generate_sql`
- [ ] `db_schema_sync_preview_sql`
- [ ] `db_batch_table_ddl`
- [ ] `db_data_sync_read_sql_file`
- [ ] `db_data_sync_write_sql_file`
- [ ] `bg_task_submit_db_data_sync_sql_execute`
- [ ] `bg_task_submit_db_schema_sync_execute`

### `builtin_tool.rs` (5)

- [ ] `builtin_tool_list`
- [ ] `builtin_tool_set_internal_enabled`
- [ ] `builtin_tool_set_external_exposed`
- [ ] `builtin_tool_set_enabled`
- [ ] `builtin_tool_sync_catalog`

### `client_sync_modules.rs` (3)

- [ ] `client_sync_push_modules`
- [ ] `client_sync_pull_modules`
- [ ] `client_sync_migrate_device_tags`

### `client_sync.rs` (2)

- [ ] `client_sync_push_conversations`
- [ ] `client_sync_pull_conversations`

### `cloud/mod.rs` (14)

- [ ] `cloud_resolve_secret`
- [ ] `cloud_test`
- [ ] `cloud_list_regions`
- [ ] `cloud_get_account`
- [ ] `cloud_list_resources`
- [ ] `cloud_get_resource`
- [ ] `cloud_invoke_action`
- [ ] `cloud_get_metrics`
- [ ] `cloud_query_logs`
- [ ] `cloud_list_oss`
- [ ] `cloud_list_swas`
- [ ] `cloud_list_domains`
- [ ] `cloud_list_ecs`
- [ ] `cloud_list_certs`

### `connection.rs` (5)

- [ ] `conn_list`
- [ ] `conn_save`
- [ ] `conn_delete`
- [ ] `conn_test`
- [ ] `resolve_host`

### `database.rs` (76)

- [ ] `db_list_connections`
- [ ] `db_get_connection_secret`
- [ ] `db_save_connection`
- [ ] `db_delete_connection`
- [ ] `db_load_schema_filters`
- [ ] `db_save_schema_filters`
- [ ] `db_load_schema_tree_expanded`
- [ ] `db_save_schema_tree_expanded`
- [ ] `db_load_schema_cache`
- [ ] `db_save_schema_cache`
- [ ] `db_patch_schema_cache`
- [ ] `db_test_connection`
- [ ] `db_list_databases`
- [ ] `db_list_databases_with_stats`
- [ ] `db_list_character_sets`
- [ ] `db_create_database`
- [ ] `db_introspect_schema`
- [ ] `db_list_connection_users`
- [ ] `db_introspect_table`
- [ ] `db_table_ddl`
- [ ] `db_get_table_details`
- [ ] `db_list_table_details`
- [ ] `db_list_tables`
- [ ] `db_preview_table`
- [ ] `db_count_table`
- [ ] `db_count_tables`
- [ ] `db_execute_query`
- [ ] `db_cancel_query`
- [ ] `db_execute_query_in_session`
- [ ] `db_query_session_commit`
- [ ] `db_query_session_rollback`
- [ ] `db_query_session_close`
- [ ] `db_redis_config_get_entries`
- [ ] `db_redis_config_get`
- [ ] `db_redis_client_list`
- [ ] `db_redis_client_kill`
- [ ] `db_redis_search_keys`
- [ ] `db_redis_dbsize`
- [ ] `db_redis_key_detail`
- [ ] `db_redis_set_key`
- [ ] `db_redis_delete_key`
- [ ] `db_redis_slowlog`
- [ ] `db_redis_info`
- [ ] `db_redis_memory_stats`
- [ ] `db_redis_memory_doctor`
- [ ] `db_redis_memory_purge`
- [ ] `db_redis_config_set`
- [ ] `db_redis_config_rewrite`
- [ ] `db_redis_flush_db`
- [ ] `db_redis_flush_all`
- [ ] `db_redis_stream_range`
- [ ] `db_redis_stream_groups`
- [ ] `db_redis_stream_consumers`
- [ ] `db_redis_stream_pending`
- [ ] `db_redis_stream_monitor`
- [ ] `db_redis_stream_ack`
- [ ] `db_redis_stream_claim`
- [ ] `db_redis_stream_group_create`
- [ ] `db_redis_stream_group_destroy`
- [ ] `db_redis_stream_trim`
- [ ] `db_redis_stream_cleanup_inactive_consumers`
- [ ] `db_redis_acl_list`
- [ ] `db_redis_acl_getuser`
- [ ] `db_redis_acl_setuser`
- [ ] `db_redis_acl_deluser`
- [ ] `db_redis_hash_set_field`
- [ ] `db_redis_hash_del_fields`
- [ ] `db_redis_list_push`
- [ ] `db_redis_list_remove`
- [ ] `db_redis_set_add`
- [ ] `db_redis_set_remove`
- [ ] `db_redis_zset_add`
- [ ] `db_redis_zset_remove`
- [ ] `db_redis_expire_key`
- [ ] `db_qdrant_delete_points`
- [ ] `db_refresh_schema_node`

### `db_danger.rs` (3)

- [ ] `db_restart_service`
- [ ] `db_drop_table`
- [ ] `db_drop_database`

### `db_mysql_export.rs` (5)

- [ ] `db_mysql_export_list`
- [ ] `db_mysql_export_save_as`
- [ ] `db_mysql_export_delete`
- [ ] `bg_task_submit_db_mysql_export`
- [ ] `bg_task_submit_db_mysql_import`

### `db_sql_exec_log.rs` (7)

- [ ] `db_sql_exec_append`
- [ ] `db_sql_exec_list`
- [ ] `db_sql_exec_result`
- [ ] `db_sql_exec_set_pinned`
- [ ] `db_sql_exec_delete`
- [ ] `db_sql_exec_clear`
- [ ] `db_sql_exec_rebind_file`

### `db_sql_files.rs` (2)

- [ ] `db_sql_files_load`
- [ ] `db_sql_files_save`

### `db_sync_diff_cache.rs` (1)

- [ ] `db_sync_row_diff_page`

### `db_tree_chart_files.rs` (2)

- [ ] `db_tree_chart_files_load`
- [ ] `db_tree_chart_files_save`

### `dbx_catalog.rs` (3)

- [ ] `plugin_dbx_catalog`
- [ ] `plugin_dbx_install`
- [ ] `plugin_dbx_install_catalog_engines`

### `debug.rs` (1)

- [ ] `debug_open_devtools`

### `docker/compose.rs` (4)

- [ ] `docker_list_compose_projects`
- [ ] `docker_compose_action`
- [ ] `docker_read_compose_files`
- [ ] `docker_write_compose_files`

### `docker/connection.rs` (11)

- [ ] `docker_get_connection_secret`
- [ ] `docker_list_connections`
- [ ] `docker_probe_connection`
- [ ] `docker_reset_ssh_session`
- [ ] `docker_get_local_engine_status`
- [ ] `docker_start_local_engine`
- [ ] `docker_get_overview`
- [ ] `docker_read_daemon_config`
- [ ] `docker_write_daemon_config`
- [ ] `docker_restart_daemon`
- [ ] `docker_get_system_disk_usage`

### `docker/containers.rs` (8)

- [ ] `docker_list_containers`
- [ ] `docker_list_container_stats`
- [ ] `docker_inspect_container`
- [ ] `docker_container_action`
- [ ] `docker_container_logs`
- [ ] `docker_clear_container_logs`
- [ ] `docker_list_container_log_infos`
- [ ] `docker_create_container`

### `docker/exec.rs` (6)

- [ ] `docker_exec_command`
- [ ] `docker_create_exec_session`
- [ ] `docker_create_host_shell_session`
- [ ] `docker_exec_write`
- [ ] `docker_exec_resize`
- [ ] `docker_exec_close`

### `docker/images.rs` (12)

- [ ] `docker_list_images`
- [ ] `docker_remove_image`
- [ ] `docker_inspect_image`
- [ ] `docker_image_history`
- [ ] `docker_prune_images`
- [ ] `docker_search_images`
- [ ] `docker_prune_build_cache`
- [ ] `docker_pull_image`
- [ ] `docker_push_image`
- [ ] `docker_tag_image`
- [ ] `docker_build_image`
- [ ] `docker_host_run_cli`

### `docker/logs.rs` (4)

- [ ] `docker_stream_container_logs`
- [ ] `docker_stop_log_stream`
- [ ] `docker_stream_stats`
- [ ] `docker_stop_stats_stream`

### `docker/networks.rs` (7)

- [ ] `docker_list_networks`
- [ ] `docker_create_network`
- [ ] `docker_remove_network`
- [ ] `docker_prune_networks`
- [ ] `docker_inspect_network`
- [ ] `docker_connect_network`
- [ ] `docker_disconnect_network`

### `docker/sidebar_cache.rs` (4)

- [ ] `docker_load_sidebar_cache`
- [ ] `docker_patch_sidebar_cache`
- [ ] `docker_remove_sidebar_cache`
- [ ] `docker_list_sidebar_cache_page`

### `docker/ssh_detect.rs` (3)

- [ ] `docker_probe_ssh_docker`
- [ ] `docker_list_ssh_hosts`
- [ ] `docker_scan_ssh_docker_hosts`

### `docker/swarm.rs` (17)

- [ ] `docker_swarm_init`
- [ ] `docker_swarm_join`
- [ ] `docker_swarm_leave`
- [ ] `docker_swarm_inspect`
- [ ] `docker_service_list`
- [ ] `docker_service_create`
- [ ] `docker_service_update`
- [ ] `docker_service_remove`
- [ ] `docker_service_logs`
- [ ] `docker_node_list`
- [ ] `docker_node_inspect`
- [ ] `docker_node_update`
- [ ] `docker_node_remove`
- [ ] `docker_stack_deploy`
- [ ] `docker_stack_list`
- [ ] `docker_stack_remove`
- [ ] `docker_stack_services`

### `docker/volumes.rs` (10)

- [ ] `docker_list_volumes`
- [ ] `docker_create_volume`
- [ ] `docker_remove_volume`
- [ ] `docker_inspect_volume`
- [ ] `docker_prune_volumes`
- [ ] `docker_list_container_dir`
- [ ] `docker_read_container_file`
- [ ] `docker_write_container_file`
- [ ] `docker_list_volume_dir`
- [ ] `docker_read_volume_file`

### `exec.rs` (1)

- [ ] `execute_action`

### `external.rs` (3)

- [ ] `plugin_external_analyze_npm`
- [ ] `plugin_external_convert_npm`
- [ ] `plugin_external_search_npm`

### `file_index.rs` (7)

- [ ] `file_index_build`
- [ ] `file_index_search`
- [ ] `file_index_status`
- [ ] `file_index_clear`
- [ ] `file_index_cancel`
- [ ] `file_index_storage_info`
- [ ] `set_file_index_storage_dir`

### `file_manager.rs` (14)

- [ ] `file_list_connections`
- [ ] `file_save_connection`
- [ ] `file_test_connection`
- [ ] `file_list_dir`
- [ ] `file_s3_search`
- [ ] `file_read_file`
- [ ] `file_upload_file`
- [ ] `file_download_file`
- [ ] `file_mkdir`
- [ ] `file_rename`
- [ ] `file_delete`
- [ ] `file_local_system_info`
- [ ] `file_local_quick_paths`
- [ ] `file_local_temp_dir`

### `file_transfer/mod.rs` (10)

- [ ] `file_transfer_plan`
- [ ] `file_transfer_upload_local_bytes`
- [ ] `file_transfer_enqueue`
- [ ] `file_transfer_list`
- [ ] `file_transfer_cancel`
- [ ] `file_transfer_retry`
- [ ] `file_transfer_clear_finished`
- [ ] `file_transfer_dismiss`
- [ ] `file_transfer_set_concurrency`
- [ ] `file_transfer_set_rate_limit`

### `fileio.rs` (1)

- [ ] `write_text_file`

### `grpc.rs` (4)

- [ ] `grpc_connect`
- [ ] `grpc_call`
- [ ] `grpc_close`
- [ ] `grpc_list_connections`

### `knowledge_source.rs` (9)

- [ ] `ks_sources_of`
- [ ] `ks_config_get`
- [ ] `ks_config_save`
- [ ] `ks_secret_save`
- [ ] `ks_secret_has`
- [ ] `ks_test`
- [ ] `ks_sync_now`
- [ ] `ks_sync_rebuild`
- [ ] `ks_status`

### `knowledge_vector.rs` (8)

- [ ] `embedding_provider_sync`
- [ ] `embedding_provider_get`
- [ ] `knowledge_vectorize`
- [ ] `knowledge_vector_status`
- [ ] `knowledge_list_chunks`
- [ ] `knowledge_delete_chunks`
- [ ] `knowledge_recall_test`
- [ ] `knowledge_query_document`

### `knowledge.rs` (15)

- [ ] `knowledge_list`
- [ ] `knowledge_get`
- [ ] `knowledge_save`
- [ ] `knowledge_delete`
- [ ] `knowledge_search`
- [ ] `knowledge_tags`
- [ ] `knowledge_increment_usage`
- [ ] `knowledge_todo_list`
- [ ] `knowledge_todo_save`
- [ ] `knowledge_todo_delete`
- [ ] `knowledge_import_pdf`
- [ ] `knowledge_list_revisions`
- [ ] `knowledge_restore_revision`
- [ ] `knowledge_save_asset`
- [ ] `knowledge_asset_path`

### `local_file_log.rs` (6)

- [ ] `local_log_open`
- [ ] `local_log_read_lines`
- [ ] `local_log_tail_initial`
- [ ] `local_log_search`
- [ ] `local_log_tail_start`
- [ ] `local_log_tail_stop`

### `local_runtime.rs` (8)

- [ ] `local_runtime_probe`
- [ ] `local_runtime_refresh_catalog`
- [ ] `local_runtime_start_ollama`
- [ ] `local_runtime_install_ollama`
- [ ] `local_runtime_ollama_pull`
- [ ] `local_runtime_ollama_delete`
- [ ] `local_runtime_probe_openai_compat`
- [ ] `local_runtime_ollama_download_url`

### `local_space.rs` (15)

- [ ] `local_space_status`
- [ ] `local_space_complete`
- [ ] `local_space_rebuild_repo`
- [ ] `local_space_sync`
- [ ] `local_space_claim_status`
- [ ] `local_space_claim_choose`
- [ ] `local_space_storage_get`
- [ ] `local_space_storage_put`
- [ ] `local_space_list_conflicts`
- [ ] `local_space_delete_conflict`
- [ ] `local_space_read_conflict`
- [ ] `local_space_restore_conflict`
- [ ] `local_space_storage_copy`
- [ ] `local_space_storage_purge`
- [ ] `local_space_navicat_present`

### `log.rs` (2)

- [ ] `get_backend_logs`
- [ ] `clear_backend_logs`

### `marketplace.rs` (12)

- [ ] `plugin_registry_sources_list`
- [ ] `plugin_registry_source_add`
- [ ] `plugin_registry_source_remove`
- [ ] `plugin_registry_source_set_enabled`
- [ ] `plugin_registry_source_set_token`
- [ ] `plugin_registry_source_test`
- [ ] `plugin_registry_confirm_key`
- [ ] `plugin_market_catalog`
- [ ] `plugin_resolve_plan`
- [ ] `plugin_install_version`
- [ ] `plugin_check_updates`
- [ ] `plugin_update_all`

### `mcp.rs` (7)

- [ ] `mcp_list_services`
- [ ] `mcp_upsert_service`
- [ ] `mcp_delete_service`
- [ ] `mcp_set_service_enabled`
- [ ] `mcp_set_service_running`
- [ ] `mcp_list_service_tools`
- [ ] `mcp_call_tool`

### `mesh.rs` (7)

- [ ] `mesh_start`
- [ ] `mesh_stop`
- [ ] `mesh_stop_team`
- [ ] `mesh_status`
- [ ] `mesh_list`
- [ ] `mesh_request_sync_key`
- [ ] `mesh_peer_ips`

### `module_window.rs` (4)

- [ ] `ensure_module_window_prewarm`
- [ ] `open_module_window`
- [ ] `hide_window_to_tray`
- [ ] `show_window_from_tray`

### `navicat.rs` (2)

- [ ] `decrypt_navicat_password`
- [ ] `decrypt_navicat_passwords`

### `official_catalog.rs` (2)

- [ ] `plugin_official_catalog`
- [ ] `plugin_official_install`

### `panel.rs` (11)

- [ ] `panel_resolve_api_key`
- [ ] `panel_1panel_request`
- [ ] `panel_1panel_test_connection`
- [ ] `panel_1panel_app_icon`
- [ ] `panel_1panel_request_text`
- [ ] `panel_1panel_request_bytes`
- [ ] `panel_1panel_upload_file`
- [ ] `panel_bt_request`
- [ ] `panel_bt_request_get`
- [ ] `panel_bt_test_connection`
- [ ] `panel_bt_app_icon`

### `plugin_dev.rs` (6)

- [ ] `plugin_dev_import`
- [ ] `plugin_dev_watch`
- [ ] `plugin_dev_watch_project`
- [ ] `plugin_dev_unwatch`
- [ ] `plugin_dev_unlink_project`
- [ ] `plugin_dev_status`

### `plugin_ensure.rs` (1)

- [ ] `plugin_ensure_from_resources`

### `plugin_studio.rs` (9)

- [ ] `plugin_studio_list_projects`
- [ ] `plugin_studio_read_file`
- [ ] `plugin_studio_write_file`
- [ ] `plugin_studio_env_check`
- [ ] `plugin_studio_env_install`
- [ ] `plugin_studio_scaffold`
- [ ] `plugin_studio_audit_scaffold`
- [ ] `plugin_studio_remove_project`
- [ ] `plugin_studio_run`

### `plugin_submit.rs` (5)

- [ ] `plugin_studio_github_token_put`
- [ ] `plugin_studio_github_token_has`
- [ ] `plugin_studio_github_token_delete`
- [ ] `plugin_submit_preview`
- [ ] `plugin_submit_issue`

### `plugin.rs` (19)

- [ ] `plugin_install_from_file`
- [ ] `plugin_peek_manifest`
- [ ] `plugin_uninstall`
- [ ] `plugin_list`
- [ ] `plugin_manifests`
- [ ] `plugin_set_enabled`
- [ ] `plugin_invoke`
- [ ] `plugin_require_permission`
- [ ] `discovery_run`
- [ ] `plugin_confirm_resolve`
- [ ] `plugin_read_asset`
- [ ] `plugin_sandbox_net_fetch`
- [ ] `plugin_sandbox_local_ips`
- [ ] `plugin_state_get`
- [ ] `plugin_state_set`
- [ ] `plugin_secret_put`
- [ ] `plugin_secret_has`
- [ ] `plugin_secret_get`
- [ ] `plugin_secret_delete`

### `pool.rs` (1)

- [ ] `pool_get_summary`

### `presence.rs` (5)

- [ ] `presence_status`
- [ ] `presence_set_os_enabled`
- [ ] `presence_verify`
- [ ] `presence_issue_typed`
- [ ] `presence_issue_leased`

### `protocol.rs` (54)

- [ ] `serial_scan_ports`
- [ ] `serial_open`
- [ ] `serial_write`
- [ ] `serial_close`
- [ ] `serial_set_dtr`
- [ ] `serial_set_rts`
- [ ] `http_request`
- [ ] `ws_connect`
- [ ] `ws_send_text`
- [ ] `ws_send_binary`
- [ ] `ws_ping`
- [ ] `ws_close`
- [ ] `sse_connect`
- [ ] `sse_close`
- [ ] `mqtt_connect`
- [ ] `mqtt_subscribe`
- [ ] `mqtt_unsubscribe`
- [ ] `mqtt_publish`
- [ ] `mqtt_disconnect`
- [ ] `redis_pubsub_connect`
- [ ] `redis_pubsub_subscribe`
- [ ] `redis_pubsub_unsubscribe`
- [ ] `redis_pubsub_publish`
- [ ] `redis_pubsub_disconnect`
- [ ] `http_save_request`
- [ ] `http_list_requests`
- [ ] `http_delete_request`
- [ ] `http_add_history`
- [ ] `http_list_history`
- [ ] `http_clear_history`
- [ ] `http_delete_history`
- [ ] `http_rename_history`
- [ ] `http_clear_history_for_request`
- [ ] `http_save_collection`
- [ ] `http_list_collections`
- [ ] `http_delete_collection`
- [ ] `http_list_environments`
- [ ] `http_save_environment`
- [ ] `http_delete_environment`
- [ ] `sniffer_list_interfaces`
- [ ] `sniffer_start_capture`
- [ ] `sniffer_stop_capture`
- [ ] `sniffer_get_packets`
- [ ] `sniffer_get_stats`
- [ ] `modbus_connect`
- [ ] `modbus_read_coils`
- [ ] `modbus_read_discrete_inputs`
- [ ] `modbus_read_holding_registers`
- [ ] `modbus_read_input_registers`
- [ ] `modbus_write_single_coil`
- [ ] `modbus_write_single_register`
- [ ] `modbus_write_multiple_coils`
- [ ] `modbus_write_multiple_registers`
- [ ] `modbus_disconnect`

### `providers/registry.rs` (2)

- [ ] `provider_registry_load`
- [ ] `provider_registry_save`

### `proxy.rs` (2)

- [ ] `set_proxy_config`
- [ ] `get_proxy_config`

### `quick_launcher.rs` (6)

- [ ] `set_app_tray_active`
- [ ] `get_app_tray_active`
- [ ] `show_quick_launcher`
- [ ] `hide_quick_launcher`
- [ ] `toggle_quick_launcher`
- [ ] `set_quick_launcher_height`

### `resource_profile.rs` (9)

- [ ] `resource_list_profiles`
- [ ] `resource_get_profile`
- [ ] `resource_find_similar`
- [ ] `resource_delete_observations`
- [ ] `resource_list_knowledge`
- [ ] `resource_compute_observation_diff`
- [ ] `resource_save_observation`
- [ ] `resource_collect_ssh_snapshot`
- [ ] `resource_collect_database_snapshot`

### `secrets_vault.rs` (5)

- [ ] `secrets_vault_status`
- [ ] `secrets_vault_unlock`
- [ ] `secrets_vault_lock`
- [ ] `secrets_vault_push`
- [ ] `secrets_vault_pull`

### `skills.rs` (15)

- [ ] `skill_get`
- [ ] `skill_list`
- [ ] `skill_create`
- [ ] `skill_update`
- [ ] `skill_remove`
- [ ] `skill_set_enabled`
- [ ] `skill_import`
- [ ] `skill_get_db`
- [ ] `skill_list_db`
- [ ] `skill_get_version_chain`
- [ ] `skill_list_applications`
- [ ] `skill_update_application_outcome`
- [ ] `skill_vectorize`
- [ ] `skill_vector_status`
- [ ] `skill_vectorize_all`

### `spring_boot_admin.rs` (2)

- [ ] `spring_boot_admin_list_instances`
- [ ] `spring_boot_admin_jvm_snapshot`

### `ssh_capabilities.rs` (5)

- [ ] `ssh_pool_probe_capabilities`
- [ ] `ssh_pool_invalidate_capabilities`
- [ ] `ssh_pool_install_tool`
- [ ] `ssh_pool_probe_panels`
- [ ] `ssh_pool_enable_panel_api`

### `ssh.rs` (62)

- [ ] `ssh_connect`
- [ ] `set_terminal_tmux_mode`
- [ ] `invalidate_tmux_cache`
- [ ] `ssh_connect_connection`
- [ ] `ssh_write`
- [ ] `ssh_resize`
- [ ] `ssh_disconnect`
- [ ] `ssh_terminal_info`
- [ ] `ssh_terminal_set_direct_mode`
- [ ] `ssh_tmux_capture_pane`
- [ ] `ssh_tmux_list_sessions`
- [ ] `ssh_tmux_list_windows`
- [ ] `ssh_tmux_tab_stats`
- [ ] `ssh_tmux_kill_session`
- [ ] `ssh_tmux_attach_session`
- [ ] `ssh_pool_load_overview`
- [ ] `ssh_pool_release`
- [ ] `ssh_pool_fetch_stats`
- [ ] `ssh_pool_get_statuses`
- [ ] `ssh_pool_get_active_sessions`
- [ ] `ssh_pool_subscribe_monitoring`
- [ ] `ssh_pool_unsubscribe_monitoring`
- [ ] `ssh_pool_load_processes`
- [ ] `ssh_pool_process_detail`
- [ ] `ssh_pool_kill_process`
- [ ] `ssh_pool_exec_command`
- [ ] `ssh_pool_create_run_script`
- [ ] `ssh_pool_probe_all`
- [ ] `sftp_list`
- [ ] `sftp_download`
- [ ] `sftp_cache_for_preview`
- [ ] `sftp_probe_media`
- [ ] `sftp_open_media_stream`
- [ ] `sftp_close_media_stream`
- [ ] `sftp_upload`
- [ ] `sftp_mkdir`
- [ ] `sftp_remove`
- [ ] `sftp_rename`
- [ ] `sftp_chmod`
- [ ] `ssh_pool_download_install_binary`
- [ ] `ssh_pool_list_archive_entries`
- [ ] `ssh_pool_install_archive_tool`
- [ ] `ssh_sync_config_hosts`
- [ ] `ssh_list_config_hosts`
- [ ] `ssh_connect_config_host`
- [ ] `ssh_process_list`
- [ ] `ssh_create_tunnel`
- [ ] `ssh_close_tunnel`
- [ ] `ssh_list_tunnels`
- [ ] `ssh_list_keys`
- [ ] `ssh_read_key_public`
- [ ] `ssh_read_key_private`
- [ ] `ssh_generate_key`
- [ ] `ssh_import_key`
- [ ] `ssh_delete_key`
- [ ] `ssh_rename_key`
- [ ] `sftp_log_open`
- [ ] `sftp_log_read_lines`
- [ ] `sftp_log_tail_initial`
- [ ] `sftp_log_search`
- [ ] `sftp_log_tail_start`
- [ ] `sftp_log_tail_stop`

### `storage_team.rs` (1)

- [ ] `storage_switch_team`

### `sync_key_relay_inbox.rs` (2)

- [ ] `sync_key_relay_inbox_start`
- [ ] `sync_key_relay_inbox_stop`

### `sync_master_key.rs` (4)

- [ ] `sync_master_key_status`
- [ ] `sync_master_key_get_or_create`
- [ ] `sync_master_key_clear`
- [ ] `sync_master_key_validate`

### `sync_pairing_crypto.rs` (3)

- [ ] `sync_pairing_create_keypair`
- [ ] `sync_pairing_wrap_key`
- [ ] `sync_pairing_unwrap_and_store`

### `sync_team_key.rs` (9)

- [ ] `sync_team_key_status`
- [ ] `sync_team_key_get_or_create`
- [ ] `sync_team_key_export_for_miniapp`
- [ ] `sync_team_key_clear`
- [ ] `sync_team_key_export_file`
- [ ] `sync_team_key_import_file`
- [ ] `sync_team_key_generate_ephemeral_keypair`
- [ ] `sync_team_key_wrap_for_relay`
- [ ] `sync_team_key_unwrap_from_relay`

### `system_apps.rs` (3)

- [ ] `get_system_app_icons`
- [ ] `list_system_apps`
- [ ] `launch_system_app`

### `system.rs` (5)

- [ ] `list_system_fonts`
- [ ] `local_fetch_stats`
- [ ] `local_list_processes`
- [ ] `local_process_detail`
- [ ] `local_kill_process`

### `tag.rs` (15)

- [ ] `tag_list_tree`
- [ ] `tag_list_used_by`
- [ ] `tag_create`
- [ ] `tag_rename`
- [ ] `tag_move`
- [ ] `tag_delete`
- [ ] `tag_set_color`
- [ ] `resource_list_tags`
- [ ] `resource_set_tags`
- [ ] `resource_add_tag`
- [ ] `resource_remove_tag`
- [ ] `resource_set_system_tag`
- [ ] `tag_query_resources`
- [ ] `tag_suggest`
- [ ] `search_everywhere`

### `task.rs` (8)

- [ ] `task_list`
- [ ] `task_get`
- [ ] `task_save`
- [ ] `task_update_status`
- [ ] `task_delete`
- [ ] `task_run`
- [ ] `task_stop`
- [ ] `task_get_output`

### `team_resource_copy.rs` (1)

- [ ] `team_copy_resource_to_team`

### `team_share_inbox.rs` (2)

- [ ] `team_share_inbox_start`
- [ ] `team_share_inbox_stop`

### `team_sync.rs` (7)

- [ ] `team_share_push`
- [ ] `team_sync_list_shares`
- [ ] `team_sync_fetch_share`
- [ ] `team_sync_push_modules`
- [ ] `team_sync_pull_modules`
- [ ] `team_sync_peek_modules`
- [ ] `team_sync_delete_resources`

### `teams.rs` (10)

- [ ] `team_list`
- [ ] `team_create`
- [ ] `team_dissolve`
- [ ] `team_list_members`
- [ ] `team_add_member`
- [ ] `team_update_member`
- [ ] `team_remove_member`
- [ ] `team_create_invite`
- [ ] `team_join_by_invite`
- [ ] `team_mesh_auth_key`

### `terminal_history.rs` (6)

- [ ] `terminal_history_load_session`
- [ ] `terminal_history_upsert_blocks`
- [ ] `terminal_history_remove_block`
- [ ] `terminal_history_clear_session`
- [ ] `terminal_history_clear_all`
- [ ] `terminal_history_counts`

### `terminal.rs` (6)

- [ ] `create_terminal`
- [ ] `write_terminal`
- [ ] `resize_terminal`
- [ ] `close_terminal`
- [ ] `terminal_snapshot`
- [ ] `list_shells`

### `third_party_account.rs` (3)

- [ ] `third_party_account_list`
- [ ] `third_party_account_upsert`
- [ ] `third_party_account_delete`

### `todo.rs` (9)

- [ ] `todo_list_list`
- [ ] `todo_list_save`
- [ ] `todo_list_delete`
- [ ] `todo_task_list`
- [ ] `todo_task_get`
- [ ] `todo_task_save`
- [ ] `todo_task_delete`
- [ ] `todo_step_save`
- [ ] `todo_step_delete`

### `updater.rs` (2)

- [ ] `check_update`
- [ ] `install_update`

### `web_search.rs` (10)

- [ ] `web_search_get_config`
- [ ] `web_search_set_config`
- [ ] `web_search_set_exa_key`
- [ ] `web_search_exa_key_configured`
- [ ] `web_search_set_zhihu_secret`
- [ ] `web_search_zhihu_secret_configured`
- [ ] `web_search_set_jina_key`
- [ ] `web_search_jina_key_configured`
- [ ] `web_search_test_backend`
- [ ] `web_search_test_fetch`

### `workflow.rs` (8)

- [ ] `workflow_list`
- [ ] `workflow_get`
- [ ] `workflow_save`
- [ ] `workflow_delete`
- [ ] `workflow_executions`
- [ ] `workflow_run`
- [ ] `workflow_stop`
- [ ] `workflow_get_execution`

### `workspace_window.rs` (19)

- [ ] `workspace_window_debug_log`
- [ ] `cleanup_expired_handoffs`
- [ ] `workspace_window_debug_log_read`
- [ ] `workspace_window_debug_log_path`
- [ ] `write_workspace_window_handoff`
- [ ] `read_workspace_window_handoff`
- [ ] `clear_workspace_window_handoff`
- [ ] `close_all_workspace_windows`
- [ ] `app_exit`
- [ ] `window_label_at_screen_point`
- [ ] `window_z_order`
- [ ] `main_window_show_splash`
- [ ] `main_window_reveal`
- [ ] `boot_splash_progress`
- [ ] `window_bounds_get_main`
- [ ] `window_bounds_set_main`
- [ ] `window_bounds_get_workspace`
- [ ] `window_bounds_set_workspace`
- [ ] `open_workspace_window`

