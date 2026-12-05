# Native GPUI UI

## Required: match legacy OpenIDEA

- Read the matching legacy view, styles, and action handlers before porting a screen or flow. Match the
  layout, dimensions, spacing, type, colors, icons, and control states in GPUI. The kit's default styling
  is a starting point; adapt its supported options to the legacy reference.
- Compare both apps at the same platform, theme, window size, display scale, and UI state. Check Islands
  Light and Islands Dark at normal and narrow sizes. Use screenshots from both apps for visual evidence.
- Exercise the same actions and shortcuts, focus changes, dialogs, cancellation, and empty, loading, and
  error states that apply to the slice. Reuse the existing Rust backend through the native UI adapters.
- Keep each commit focused. Call a slice partial until both visual and functional parity are verified;
  record any remaining gaps in the review notes.

## Required: use `gpuikit` components

1. Before adding or replacing any control or layout, check the `gpuikit` version resolved in
   `Cargo.lock` for `ui/Cargo.toml`. For 0.9.0, use the
   [versioned API docs](https://docs.rs/gpuikit/0.9.0/gpuikit/) or the published source at
   `${CARGO_HOME:-$HOME/.cargo}/registry/src/*/gpuikit-0.9.0/`. Start with `src/elements.rs`,
   `src/layout.rs`, and `examples/showcase.rs`. Check feature flags when a component is gated, such
   as `editor`. `gpuikit` is a different crate from `gpui-kit`.
2. Use or compose the built-in components. Start with `gpuikit::elements::button::Button` and
   `gpuikit::elements::text_field::TextField`; look in the `icon_button`, `select`, `context_menu`,
   `dialog`, `tabs`, `table`, `splitter`, and `scroll_area` modules for other controls. For layout,
   use helpers such as `gpuikit::layout::h_stack`, `v_stack`, `centered`, and `justified_row`.
   Adapt the kit's supported options and styles to the IDE.
3. Never build a control or container from `gpui::div()`, an imported `div()`, or other low-level
   GPUI elements when the kit can provide it. Use a raw fallback only after verifying that the
   resolved kit version cannot provide the needed behavior through a component or composition. Keep
   the fallback as small as possible. Explain the missing capability beside it and cite the versioned
   docs or exact registry module checked in the change notes.

GPUI's application, window, context, entity, and `Render` APIs are still used to host and wire the UI.
Follow the [commit rules](../COMMIT_RULES.md) and run `make precommit` from the workspace root.
