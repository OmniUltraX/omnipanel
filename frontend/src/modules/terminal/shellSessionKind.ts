import { localShellPlatform } from "../../lib/localTerminalShell";
import { findTerminalPane } from "../../stores/terminalStore";
import { getXterm } from "./xtermRegistry";

const EXPLICIT_NON_POWERSHELL = new Set([
  "bash",
  "zsh",
  "fish",
  "cmd",
  "wsl",
]);

/** 屏幕上的 PowerShell 主提示符，如 `PS C:\\Users\\chaoj>`。不含续行 `>>`。 */
export function lineLooksLikePowerShellPrompt(line: string): boolean {
  return /^PS\s+\S.*>\s*$/u.test(line.replace(/\s+$/u, ""));
}

function bufferShowsPowerShellPrompt(sessionId: string): boolean {
  const buf = getXterm(sessionId)?.buffer?.active;
  if (!buf) return false;
  const end = buf.baseY + buf.cursorY;
  const from = Math.max(0, end - 12);
  for (let y = end; y >= from; y -= 1) {
    const line = buf.getLine(y)?.translateToString(true) ?? "";
    if (lineLooksLikePowerShellPrompt(line)) return true;
  }
  return false;
}

/**
 * 直通清行 / ConPTY 改写必须认准 PowerShell。
 * 新建本地终端的标签是「Shell」、shellSpec 为空，后端在 Windows 上仍会启动
 * pwsh / powershell。只看标签会把它当成 bash，把 Ctrl+K/U 打进 PSReadLine，
 * 回显成 `^K^U^C`，并留下 `>>` 续行，卡片就叠在提示符中间。
 */
export function isPowerShellSession(
  sessionId: string,
  platform = localShellPlatform(),
): boolean {
  const pane = findTerminalPane(sessionId);
  const kind = pane?.shellSpec?.kind;
  if (kind === "powershell" || kind === "powershell5") return true;
  if (kind && EXPLICIT_NON_POWERSHELL.has(kind)) return false;
  if (/powershell|pwsh/i.test(pane?.shellLabel ?? "")) return true;
  if (bufferShowsPowerShellPrompt(sessionId)) return true;
  return pane?.type === "local" && !pane.shellSpec && /^win/i.test(platform);
}
