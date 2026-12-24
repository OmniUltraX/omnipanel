# Fixture-only subset of official OmniPanel bash shell-integration
# (OSC 133 A / C / D). Official order: DEBUG trap emits C at command
# start; PROMPT_COMMAND emits D then A when the prompt is about to be
# drawn. This file does not source ~/.bashrc, official trees, or history
# dumps, and is not a product hook for user hosts.
#
# Semantics used by the native busy gate: C => Busy, A => trusted Idle.
# Missing marks fall back to a conservative heuristic in shell_run.rs
# (unknown/busy never auto-route NL Enter to AI).
#
# PS1 must be set here. An interactive bash that actually loads this
# file replaces an environment PS1 with its default \u@\h:\w prompt.
# Do not source ~/.bashrc or /etc/bash.bashrc.
PS1='\[\e[32m\]\u@\h\[\e[0m\]:\[\e[34m\]\w\[\e[0m\]\$ \[\e]133;B\a\]'
export PS1

__omnipanel_native_prompt_start() {
    printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"
    printf "\033]133;A\007"
}

__omnipanel_native_cmd_start() {
    printf "\033]133;C\007"
}

# Exit code must be captured by the caller at the top of the callback:
# assignments inside this function would overwrite $?.
__omnipanel_native_cmd_end() {
    local __ec="${1:-0}"
    printf "\033]133;D;%s\007" "$__ec"
}

__omnipanel_native_in_prompt=0
__omnipanel_native_prompt_callback() {
    local __ec=$?
    __omnipanel_native_in_prompt=1
    __omnipanel_native_cmd_end "$__ec"
    __omnipanel_native_prompt_start
    __omnipanel_native_in_prompt=0
}

PROMPT_COMMAND="__omnipanel_native_prompt_callback"
trap '(( __omnipanel_native_in_prompt == 0 )) && __omnipanel_native_cmd_start' DEBUG
