//! Deterministic UI projections; no semantic model summaries or invented output.
pub fn output_preview(output: &str, rows: usize, chars: usize) -> String {
    let mut lines = output.lines();
    let text = lines.by_ref().take(rows).collect::<Vec<_>>().join("\n");
    let cut = text.chars().count() > chars || lines.next().is_some();
    let mut text: String = text.chars().take(chars).collect();
    if text.is_empty() {
        text = "（无输出）".into();
    }
    if cut {
        text.push('…');
    }
    text
}
pub fn short_path(path: &str, max: usize) -> String {
    if path.chars().count() <= max {
        return path.into();
    }
    format!(
        "…{}",
        path.chars()
            .rev()
            .take(max.saturating_sub(1))
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>()
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previews_are_only_actual_output() {
        assert_eq!(
            output_preview("FIRST\nSECOND\nTHIRD\nFOURTH", 3, 180),
            "FIRST\nSECOND\nTHIRD…"
        );
        assert_eq!(output_preview("", 3, 180), "（无输出）");
        assert_eq!(short_path("/目录/终端/工作目录", 6).chars().count(), 6);
    }
}

/// Mechanical execution status only: never infer a semantic/model summary.
pub fn result_summary(turn: &omnipanel_app_core::AiTimelineTurn) -> String {
    use omnipanel_app_core::ConfirmState;
    if let Some(result) = &turn.result {
        let status = if result.exit_code == 0 {
            "命令已完成"
        } else {
            "命令执行失败"
        };
        format!(
            "{status} · 退出码 {}{}",
            result.exit_code,
            if result.truncated {
                " · 捕获已截断"
            } else {
                ""
            }
        )
    } else if turn.confirm == ConfirmState::Cancelled {
        "已取消 · 未写入终端".into()
    } else if turn.confirm == ConfirmState::Approved {
        "执行结果尚未回传".into()
    } else {
        "回复已接收 · 非执行结果".into()
    }
}

/// Called only for an expanded disclosure. Preserve the complete stored capture
/// and reply (which may already be bounded upstream); never silently cut again.
pub fn execution_detail_sections(
    turn: &omnipanel_app_core::AiTimelineTurn,
) -> Vec<(&'static str, String)> {
    let mut sections = Vec::new();
    if let Some(command) = &turn.command {
        sections.push(("命令", command.clone()));
    }
    if let Some(result) = &turn.result {
        sections.push((
            "执行状态",
            format!(
                "退出码 {}{}",
                result.exit_code,
                if result.truncated {
                    " · 输出捕获已截断"
                } else {
                    ""
                }
            ),
        ));
        sections.push((
            "终端输出捕获",
            if result.output.is_empty() {
                "（无输出）".into()
            } else {
                result.output.clone()
            },
        ));
    }
    // AI reply is visible in its chronological inline block, not duplicated
    // inside execution-only details.
    sections
}

#[cfg(test)]
mod result_tests {
    use super::*;
    use omnipanel_app_core::{inline_ai::ExecutionResult, AiTimelineTurn};
    #[test]
    fn result_summary_is_factual_and_details_preserve_the_full_capture() {
        let mut turn = AiTimelineTurn::start("公开渲染测试");
        turn.on_proposed("echo PRESENTATION_ONLY");
        turn.on_approved();
        assert_eq!(result_summary(&turn), "执行结果尚未回传");
        let output = format!("{}CAPTURE_END", "line\n".repeat(500));
        let reply = format!("{}REPLY_END", "reply\n".repeat(500));
        turn.followup = reply.clone();
        turn.result = Some(ExecutionResult {
            exit_code: 0,
            output: output.clone(),
            truncated: false,
        });
        assert_eq!(result_summary(&turn), "命令已完成 · 退出码 0");
        let sections = execution_detail_sections(&turn);
        assert_eq!(sections[2].1, output);
        assert_eq!(sections.len(), 3);
        assert_eq!(turn.followup, reply);
        assert!(!result_summary(&turn).contains("PRESENTATION_ONLY"));
        let result = turn.result.as_mut().unwrap();
        result.exit_code = 7;
        result.truncated = true;
        assert_eq!(
            result_summary(&turn),
            "命令执行失败 · 退出码 7 · 捕获已截断"
        );
        assert!(execution_detail_sections(&turn)[1].1.contains("捕获已截断"));
        let mut cancelled = AiTimelineTurn::start("公开渲染测试");
        cancelled.on_cancelled();
        assert_eq!(result_summary(&cancelled), "已取消 · 未写入终端");
    }
}
