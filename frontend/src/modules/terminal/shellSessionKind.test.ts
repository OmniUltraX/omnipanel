import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Terminal } from "@xterm/xterm";

const { findTerminalPane } = vi.hoisted(() => ({
  findTerminalPane: vi.fn(),
}));

vi.mock("../../stores/terminalStore", () => ({
  findTerminalPane,
}));

import { registerXterm, unregisterXterm } from "./xtermRegistry";
import {
  isPowerShellSession,
  lineLooksLikePowerShellPrompt,
} from "./shellSessionKind";

function promptTerm(line: string): Terminal {
  return {
    buffer: {
      active: {
        baseY: 0,
        cursorY: 0,
        getLine: () => ({ translateToString: () => line }),
      },
    },
  } as unknown as Terminal;
}

describe("shellSessionKind", () => {
  beforeEach(() => {
    findTerminalPane.mockReset();
    unregisterXterm("s");
  });

  it("认显式 PowerShell，也认标签", () => {
    findTerminalPane.mockReturnValue({ shellSpec: { kind: "powershell5" }, shellLabel: "Shell" });
    expect(isPowerShellSession("s", "Linux")).toBe(true);

    findTerminalPane.mockReturnValue({ shellSpec: null, shellLabel: "PowerShell 7" });
    expect(isPowerShellSession("s", "Linux")).toBe(true);
  });

  it("显式 bash / WSL 不当成 PowerShell", () => {
    findTerminalPane.mockReturnValue({
      type: "local",
      shellSpec: { kind: "wsl" },
      shellLabel: "Ubuntu (WSL)",
    });
    expect(isPowerShellSession("s", "Win32")).toBe(false);
  });

  it("Windows 默认本地终端没有 shellSpec，仍按 PowerShell 处理", () => {
    findTerminalPane.mockReturnValue({
      type: "local",
      shellSpec: null,
      shellLabel: "Shell",
    });
    expect(isPowerShellSession("s", "Win32")).toBe(true);
    expect(isPowerShellSession("s", "Linux")).toBe(false);
  });

  it("提示符是 PS> 时，即使标签是 SSH 也按 PowerShell 处理", () => {
    findTerminalPane.mockReturnValue({
      type: "remote",
      shellSpec: null,
      shellLabel: "SSH",
    });
    expect(lineLooksLikePowerShellPrompt("PS C:\\Users\\chaoj> ")).toBe(true);
    expect(lineLooksLikePowerShellPrompt(">>")).toBe(false);
    registerXterm("s", promptTerm("PS C:\\Users\\chaoj> "));
    expect(isPowerShellSession("s", "Linux")).toBe(true);
  });
});
