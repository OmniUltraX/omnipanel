# Local PTY extraction

Read-only official 0.8.58: `/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/src/terminal/` and shell resources. No claim that current0.8.59 source is installed. Preserve original license from workspace. Mechanical removal of specta UI derives; shell scripts moved to nativehome; scoped foreground/session cleanup added; Bash OSC7 and missing PS1 B marker added. No fake output. Original source SHA256:

```json
{
  "/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/src/terminal/mod.rs": "1449fee3b6af27be1d991323df7c851b61054162b3a8676e57a63169ab4670bc",
  "/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/src/terminal/config.rs": "e6714c4fab7de2e207bcf0d0e64e9ea8368b1b71f00a5cba091db1c9e6ad2566",
  "/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/src/terminal/event.rs": "60f7b2724deff398834eadb4a656d72b339c28d52722075a0126f59d5b5c670f",
  "/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/resources/shell-integration/bash.sh": "72cb8d7ab38bdee9fafdf4bb1db6e8701a926fb9b4431d352fc1d997976e24c2",
  "/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/resources/shell-integration/fish.fish": "5108e2ad7890260111b07814505c0b6f9d57bb6e14338fce0c16f817514fbff2",
  "/workspace/omnipanel-docker-check/fixed/crates/omnipanel-core/resources/shell-integration/powershell.ps1": "8018095aa57e37ae31dc611c6e1716088ed61bb7447a61f3f596d28e28f197cf"
}
```

Native first-batch safety: normal Bash opts out of user rc/keychain hooks and ordinary history-file writes via explicit SAFE_STARTUP; actual shell dynamic user/host/pwd PS1 remains. User profile integration and persistent history are not claimed migrated.
