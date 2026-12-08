/** 直通智能 Enter：命令行镜像缓冲（保守估算，不确定时由闸门 fail-open） */

export type LineBufferState = {
  text: string;
  /** 缓冲是否因复杂重绘变得不可信 */
  reliable: boolean;
};

export function createLineBuffer(): LineBufferState {
  return { text: "", reliable: true };
}

/** 处理发往 PTY 的用户输入字节，更新行缓冲 */
export function applyUserDataToLineBuffer(
  state: LineBufferState,
  data: string,
): LineBufferState {
  if (!data) return state;

  let text = state.text;
  let reliable = state.reliable;

  for (let i = 0; i < data.length; i++) {
    const ch = data[i];
    const code = ch.charCodeAt(0);
    // 焦点进出是 `\x1b[I` / `\x1b[O`。只丢掉 ESC 会把后面的 [I[O 拼进问题行。
    if (code === 0x1b) {
      const next = data[i + 1];
      if (next === "[") {
        let j = i + 2;
        while (j < data.length && data.charCodeAt(j) < 0x40) j += 1;
        if (j < data.length) {
          i = j;
          continue;
        }
      } else if (next === "O" && i + 2 < data.length) {
        i += 2;
        reliable = false;
        continue;
      }
      reliable = false;
      continue;
    }
    if (ch === "\r" || ch === "\n") {
      text = "";
      continue;
    }
    // Ctrl+U
    if (code === 0x15) {
      text = "";
      continue;
    }
    // Ctrl+C / Ctrl+G — 取消当前行
    if (code === 0x03 || code === 0x07) {
      text = "";
      continue;
    }
    // Ctrl+W 删词
    if (code === 0x17) {
      text = text.replace(/\s*\S*$/, "");
      continue;
    }
    // Backspace / DEL
    if (code === 0x7f || code === 0x08) {
      text = text.slice(0, -1);
      continue;
    }
    // 其它控制字符：标为不可信，但不清空（Tab 补全等会重绘）
    if (code < 0x20) {
      reliable = false;
      continue;
    }
    text += ch;
  }

  return { text, reliable };
}

export function resetLineBuffer(state: LineBufferState): LineBufferState {
  return { ...state, text: "", reliable: true };
}

export function markLineBufferUnreliable(state: LineBufferState): LineBufferState {
  return { ...state, reliable: false };
}
