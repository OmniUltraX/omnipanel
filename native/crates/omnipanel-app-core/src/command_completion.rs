//! 0.8.58 commandBar/{useCommandCompletion,parseCommandLine,providers/*}.ts port.
//! Reuses terminal_history's migrated fuzzy/index functions. No shell execution,
//! config import, SFTP fallback, PATH lookup or home expansion. Filesystem access
//! requires an explicit canonical scope; only a requested directory is listed.
use crate::terminal_history::{
    TerminalHistoryBlockRecord, command_history_index, history_fuzzy_score,
};
use std::{
    collections::HashSet,
    ops::Range,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub label: String,
    pub insert: String,
    pub description: String,
    pub source: &'static str,
    pub high: bool,
    pub replacement: Range<usize>, // Native InputState uses UTF8 bytes, not JS UTF16.
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    pub input: String,
    pub cursor: usize,
    pub cwd: String,
    pub local: bool,
}
#[derive(Clone, Debug)]
struct Token {
    text: String,
    span: Range<usize>,
}
// Native adapter: unlike the old whitespace-only parser, preserve quoted/escaped
// space-containing filenames. Deliberately not a shell interpreter/expander.
fn tokens(input: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let (mut start, mut text, mut quote, mut escaped) = (None, String::new(), None, false);
    for (i, ch) in input.char_indices() {
        if start.is_none() && ch.is_whitespace() {
            continue;
        }
        start.get_or_insert(i);
        if escaped {
            text.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                text.push(ch);
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if ch.is_whitespace() {
            out.push(Token {
                text: std::mem::take(&mut text),
                span: start.take().unwrap()..i,
            });
        } else {
            text.push(ch);
        }
    }
    if let Some(start) = start {
        if escaped {
            text.push('\\');
        }
        out.push(Token {
            text,
            span: start..input.len(),
        });
    }
    out
}
fn active(ctx: &Context) -> Option<(Vec<Token>, Token, bool)> {
    if ctx.cursor > ctx.input.len() || !ctx.input.is_char_boundary(ctx.cursor) {
        return None;
    }
    let list = tokens(&ctx.input);
    let found = list
        .iter()
        .find(|t| ctx.cursor >= t.span.start && ctx.cursor <= t.span.end)
        .cloned();
    let command = found
        .as_ref()
        .is_some_and(|t| list.first().is_some_and(|f| t.span == f.span))
        || list.is_empty();
    Some((
        list,
        found.unwrap_or(Token {
            text: String::new(),
            span: ctx.cursor..ctx.cursor,
        }),
        command,
    ))
}
#[derive(Clone, Copy, Debug)]
struct Policy {
    dirs_only: bool,
    prefer_files: bool,
}
fn policy(cmd: &str) -> Option<Policy> {
    Some(match cmd {
        "cd" | "rmdir" | "pushd" | "popd" => Policy {
            dirs_only: true,
            prefer_files: false,
        },
        "cat" | "vim" | "nvim" | "nano" | "vi" | "less" | "more" | "head" | "tail" | "source"
        | "open" | "code" | "bat" => Policy {
            dirs_only: false,
            prefer_files: true,
        },
        "ls" | "ll" | "find" | "mkdir" | "tree" | "du" | "cp" | "mv" | "rm" | "touch" | "chmod"
        | "chown" | "scp" | "tar" | "unzip" | "zip" | "grep" | "rg" => Policy {
            dirs_only: false,
            prefer_files: false,
        },
        _ => return None,
    })
}
#[derive(Clone, Debug)]
pub struct PathRequest {
    pub directory: PathBuf,
    prefix: String,
    partial: String,
    replacement: Range<usize>,
    lead_space: bool,
    policy: Policy,
}
pub fn path_request(ctx: &Context) -> Option<PathRequest> {
    let (list, token, command) = active(ctx)?;
    if !command && (token.text.starts_with('-') || token.text.starts_with('@')) {
        return None;
    }
    let pol = policy(
        &list
            .first()
            .map(|t| t.text.to_lowercase())
            .unwrap_or_default(),
    );
    let path_like = !command
        && (token.text.contains('/') || token.text.starts_with('.') || token.text.starts_with('~'));
    if pol.is_none() && !path_like {
        return None;
    }
    let (partial, replacement, lead_space) = if command && pol.is_some() {
        (
            String::new(),
            token.span.end..ctx.cursor.max(token.span.end),
            true,
        )
    } else {
        (token.text, token.span, false)
    };
    let slash = partial.rfind('/');
    let prefix = slash.map_or(partial.clone(), |i| partial[i + 1..].to_owned());
    let dir_part = slash.map_or("", |i| &partial[..=i]);
    let directory = if partial.starts_with('/') {
        PathBuf::from(dir_part)
    } else {
        Path::new(&ctx.cwd).join(dir_part)
    };
    Some(PathRequest {
        directory,
        prefix,
        partial,
        replacement,
        lead_space,
        policy: pol.unwrap_or(Policy {
            dirs_only: false,
            prefer_files: false,
        }),
    })
}
/// Same static defaults as official templateProvider.ts; NOT a command/user
/// library, executable discovery or permission to run anything.
pub fn synchronous(ctx: &Context, records: &[TerminalHistoryBlockRecord]) -> Vec<Candidate> {
    if path_request(ctx).is_some() {
        return vec![];
    }
    let Some((list, token, command)) = active(ctx) else {
        return vec![];
    };
    if token.text.starts_with('@')
        || (!command && (token.text.starts_with('/') || token.text.starts_with('.')))
    {
        return vec![];
    }
    let mut out = Vec::new();
    // A history item is an entire command: replace the entire draft rather than
    // splice a full history command inside an argument (old provider edge case).
    for row in command_history_index(records, &ctx.input)
        .into_iter()
        .take(20)
    {
        out.push(Candidate {
            label: row.command.clone(),
            insert: row.command,
            description: "已保存 Shell 历史".into(),
            source: "history",
            high: false,
            replacement: 0..ctx.input.len(),
        });
    }
    let root = list
        .first()
        .map(|t| t.text.to_lowercase())
        .unwrap_or_default();
    let defaults: &[&str] = if command {
        &[
            "ls",
            "cd",
            "pwd",
            "cat",
            "grep",
            "find",
            "chmod",
            "chown",
            "mkdir",
            "rm",
            "cp",
            "mv",
            "git",
            "docker",
            "kubectl",
            "npm",
            "pnpm",
            "yarn",
            "node",
            "python",
            "curl",
            "wget",
            "ssh",
            "scp",
            "tar",
            "zip",
            "unzip",
            "systemctl",
            "journalctl",
            "ps",
            "top",
            "htop",
        ]
    } else {
        match root.as_str() {
            "git" => &[
                "status", "log", "diff", "add", "commit", "push", "pull", "checkout", "branch",
                "merge", "rebase", "stash",
            ],
            "docker" => &[
                "ps", "images", "logs", "exec", "run", "stop", "start", "restart", "compose",
                "build", "pull", "push",
            ],
            "npm" | "pnpm" | "yarn" => {
                &["install", "run", "test", "build", "start", "ci", "publish"]
            }
            _ => &[],
        }
    };
    let prefix = token.text.to_lowercase();
    out.extend(
        defaults
            .iter()
            .filter(|d| d.starts_with(&prefix))
            .take(if command { 15 } else { 30 })
            .map(|d| Candidate {
                label: (*d).into(),
                insert: (*d).into(),
                description: if command {
                    "旧版常用命令".into()
                } else {
                    format!("{root} 子命令")
                },
                source: "template",
                high: !command,
                replacement: token.span.clone(),
            }),
    );
    merge(out)
}
/// Old high-first, stable provider order, max30. Cross-provider duplicate inserts
/// are removed too: two identical fill actions must not look like two choices.
pub fn merge(rows: impl IntoIterator<Item = Candidate>) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    let (mut high, mut normal) = (vec![], vec![]);
    for row in rows {
        if !seen.insert((row.insert.clone(), row.replacement.clone())) {
            continue;
        }
        if row.high {
            high.push(row)
        } else {
            normal.push(row)
        }
    }
    high.extend(normal);
    high.truncate(30);
    high
}
fn quote_path(path: &str) -> String {
    if path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-'))
    {
        path.into()
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}
/// No remote->local fallback, no arbitrary HOME traversal, no file contents.
/// No recursion; no symlink directories offered for drilling outside the scope.
pub fn paths(ctx: &Context, scope: Option<&Path>) -> Result<Vec<Candidate>, String> {
    let Some(req) = path_request(ctx) else {
        return Ok(vec![]);
    };
    if !ctx.local {
        return Err("SSH 路径补全未迁移（SFTP unsupported）；不会使用本地文件系统".into());
    }
    if ctx.cwd.is_empty() || !Path::new(&ctx.cwd).is_absolute() {
        return Err("未取得当前真实 cwd；路径补全禁用".into());
    }
    if req.partial.starts_with('~') {
        return Err("~ 展开未迁移；请用真实 cwd 相对路径".into());
    }
    let root = scope
        .ok_or("本地路径补全已禁用；请在终端操作→终端设置选择补全根（OMNIPANEL_NATIVE_COMPLETION_ROOT 仅兼容覆盖）")?
        .canonicalize()
        .map_err(|e| format!("路径范围不可用：{e}"))?;
    let dir = req
        .directory
        .canonicalize()
        .map_err(|e| format!("目录不可用：{e}"))?;
    if !dir.starts_with(&root) {
        return Err("目录超出显式补全范围；未遍历该目录".into());
    }
    let mut scored = vec![];
    for entry in std::fs::read_dir(&dir)
        .map_err(|e| format!("目录不可读：{e}"))?
        .take(4096)
    {
        let Ok(entry) = entry else { continue };
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.chars().any(char::is_control)
            || (!req.prefix.starts_with('.') && name.starts_with('.'))
        {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let is_dir = kind.is_dir();
        if req.policy.dirs_only && !is_dir {
            continue;
        }
        if kind.is_symlink() {
            continue;
        } // no scope escapes or remote/mounted probes
        let score = history_fuzzy_score(&req.prefix, &name);
        if score <= 0 {
            continue;
        }
        let preference = if req.policy.prefer_files {
            !is_dir
        } else {
            is_dir
        };
        scored.push((name, is_dir, score, preference));
    }
    scored.sort_by(|a, b| b.2.cmp(&a.2).then(b.3.cmp(&a.3)).then(a.0.cmp(&b.0)));
    Ok(scored
        .into_iter()
        .take(20)
        .map(|(name, is_dir, _, _)| {
            let lead = &req.partial[..req.partial.len() - req.prefix.len()];
            let body = format!("{lead}{name}{}", if is_dir { "/" } else { "" });
            Candidate {
                label: format!("{name}{}", if is_dir { "/" } else { "" }),
                insert: format!(
                    "{}{}",
                    if req.lead_space { " " } else { "" },
                    quote_path(&body)
                ),
                description: dir.display().to_string(),
                source: "path",
                high: true,
                replacement: req.replacement.clone(),
            }
        })
        .collect())
}
pub fn apply(input: &str, candidate: &Candidate) -> Option<(String, usize)> {
    let range = &candidate.replacement;
    if range.start > range.end
        || range.end > input.len()
        || !input.is_char_boundary(range.start)
        || !input.is_char_boundary(range.end)
    {
        return None;
    }
    let after = &input[range.end..];
    let space = if !after.is_empty() && !after.starts_with(char::is_whitespace) {
        " "
    } else {
        ""
    };
    let value = format!(
        "{}{}{space}{after}",
        &input[..range.start],
        candidate.insert
    );
    Some((value, range.start + candidate.insert.len() + space.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn genuine_paths_scope_quotes_unicode_and_static_origin_defaults() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("space 中文.txt"), "public").unwrap();
        std::fs::create_dir(root.path().join("folder")).unwrap();
        std::fs::write(root.path().join(".hidden"), "public").unwrap();
        let mut c = Context {
            input: "cat ".into(),
            cursor: 4,
            cwd: root.path().display().to_string(),
            local: true,
        };
        let rows = paths(&c, Some(root.path())).unwrap();
        assert_eq!(rows.len(), 2);
        let file = rows.iter().find(|r| r.label == "space 中文.txt").unwrap();
        assert_eq!(apply(&c.input, file).unwrap().0, "cat 'space 中文.txt'");
        c.input = "cat 'space 中".into();
        c.cursor = c.input.len();
        assert_eq!(paths(&c, Some(root.path())).unwrap().len(), 1);
        c.local = false;
        assert!(
            paths(&c, Some(root.path()))
                .unwrap_err()
                .contains("SFTP unsupported")
        );
        c.local = true;
        c.input = "cat ../".into();
        c.cursor = c.input.len();
        assert!(paths(&c, Some(root.path())).unwrap_err().contains("超出"));
        c.input = "git st".into();
        c.cursor = c.input.len();
        assert_eq!(synchronous(&c, &[])[0].insert, "status");
    }
    #[test]
    fn replacement_middle_utf8_and_cross_provider_dedup() {
        let c = Candidate {
            label: "文件".into(),
            insert: "'文件'".into(),
            description: String::new(),
            source: "path",
            high: true,
            replacement: 4..6,
        };
        assert_eq!(
            apply("cat ab tail", &c).unwrap(),
            ("cat '文件' tail".into(), 12)
        );
        assert_eq!(merge([c.clone(), c]).len(), 1);
    }
}
