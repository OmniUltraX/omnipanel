/**
 * 模块样式按入口原来的顺序静态引入，保证级联。
 * 这个文件只被 preloadModuleStyles 动态拉起，不进首包。
 */
import "../styles/modules/terminal.css";
import "../styles/modules/database.css";
import "../styles/modules/docker.css";
import "../styles/modules/cloud.css";
import "../styles/modules/files.css";
import "../styles/modules/knowledge.css";
import "../styles/modules/tags.css";
import "../styles/modules/protocol.css";
import "../styles/modules/server.css";
import "../styles/modules/monitoring.css";
import "../styles/modules/home-monitor.css";
import "../styles/modules/workflow.css";

export const MODULE_STYLES_LOADED = true;
