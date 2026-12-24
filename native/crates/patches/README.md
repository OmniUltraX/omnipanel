# Local patches

- `specta-2.0.0-rc.25`: replace `fmt::from_fn` so rustc 1.88 can compile the facade.
- `gpui-macros-0.3.0`: `derive_inspector_reflection.rs` used nightly-only
  `str::trim_prefix`; replaced with the stable `strip_prefix(' ').unwrap_or(...)` equivalent
  so stable rustc 1.99.1 can compile it (gpui-kit 1.0.0 depends on `gpui-macros =0.3.0`).
- `gpui-pre-macros-0.3.16`: same nightly-only `trim_prefix` fix (gpui-kit 1.0.0 re-exports
  it as `gpui_macros`).
- `gpui-0.3.0`: `src/app.rs` `GpuiBorrow` used the nightly-only `std::mem::DropGuard<T, F: FnOnce(T)>`;
  replaced with a local `DropGuard` stand-in (owns `Option<T>` + `Option<F>`, implements
  `Deref`/`DerefMut` to `T`, calls `F` with the value on drop) so stable rustc 1.99.1 compiles it.
- `gpui-pre-linux-0.3.12`: 0.3.12 X11 min-size hint patch, kept on disk for reference.
  gpui-kit 1.0 moved the Linux backend to `gpui_platform_linux`, so this crate is no longer
  in the dependency graph and its `[patch.crates-io]` entry was removed.

## Evaluated but not applied: ash `debug` feature

`ash` 0.38 default features are `loaded`, `debug`, and `std`. The `debug` feature only
gates `Debug` derives on Vulkan types (not the Vulkan loader).
`gpu-allocator` 0.28 depends on `ash` with `default-features = false, features = ["debug"]`
and `#[derive(Debug)]` on structs that contain `ash`/`vk` types, so turning `debug` off
without also patching `gpu-allocator` would fail to compile.

That coordinated patch was not applied: it cannot be compile-tested under the current
~1.3 GiB MemAvailable, and it is not enough by itself to make a -j1 start safe today.

GPUI Kit default features (`component`, `assets`) and Linux `x11`/`wayland` were left on,
because they are required for a real window and DataTable, not optional extras.
