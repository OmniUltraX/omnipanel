import { describe, expect, it } from "vitest";

import {
  passthroughPromptHintEligibleScreenLine,
  shouldPaintPassthroughPromptHint,
} from "./passthroughPromptHint";

describe("passthroughPromptHintEligibleScreenLine", () => {
  it("空提示符可显示灰色占位", () => {
    expect(passthroughPromptHintEligibleScreenLine("root@cszn:~# ")).toBe(true);
    expect(passthroughPromptHintEligibleScreenLine("root@cszn:~#")).toBe(true);
    expect(passthroughPromptHintEligibleScreenLine("PS C:\\Users\\chaoj> ")).toBe(true);
  });

  it("路径点击 cd 回显后不再显示", () => {
    expect(passthroughPromptHintEligibleScreenLine("root@cszn:~# cd '/root' && ls")).toBe(false);
    expect(passthroughPromptHintEligibleScreenLine("root@cszn:~# cd '/root'")).toBe(false);
  });

  it("用户正在输入命令时不显示", () => {
    expect(passthroughPromptHintEligibleScreenLine("root@host:~# ls -la")).toBe(false);
    expect(passthroughPromptHintEligibleScreenLine("root@host:~# 现在的时间")).toBe(false);
  });

  it("普通输出行不显示", () => {
    expect(passthroughPromptHintEligibleScreenLine("total 128")).toBe(false);
  });

  it("空终端（prompt 还没出来）不显示", () => {
    expect(passthroughPromptHintEligibleScreenLine("")).toBe(false);
    expect(passthroughPromptHintEligibleScreenLine("   ")).toBe(false);
  });
});

describe("shouldPaintPassthroughPromptHint", () => {
  it("正常连接后有空提示符时允许显示", () => {
    expect(shouldPaintPassthroughPromptHint()).toBe(true);
    // 资格仍由空提示符行决定：有 prompt 才显示，空屏不显示
    expect(passthroughPromptHintEligibleScreenLine("root@host:~# ")).toBe(true);
  });
});
