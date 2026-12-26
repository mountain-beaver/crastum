{
  description = "Atlas: learning workspace (Tauri 2 + Rust core + Svelte 5 UI) development shell";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };

      # Toolchain from rust-toolchain.toml (single source of truth for rustup users too).
      rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;

      # Must equal the wasm-bindgen crate version pinned in crates/web/Cargo.toml
      # (`=0.2.130`). automation/build-wasm.sh refuses to run on a mismatch.
      wasmBindgenCli = pkgs.wasm-bindgen-cli_0_2_130;

      # Playwright: Python bindings and browsers from the same nixpkgs revision.
      python = pkgs.python3.withPackages (ps: [
        ps.playwright
        ps.pillow
        # D2 browser suite (ui/tests/e2e): runner and parallel workers.
        ps.pytest
        ps.pytest-xdist
      ]);

      # Libraries Tauri 2 needs on Linux (tauri.app/start/prerequisites, NixOS wiki "Tauri").
      tauriLibs = with pkgs; [
        webkitgtk_4_1
        gtk3
        libsoup_3
        glib
        glib-networking
        cairo
        pango
        gdk-pixbuf
        atk
        harfbuzz
        librsvg
        openssl
        dbus
        libayatana-appindicator
        xdotool # libxdo
      ];

      devShell = pkgs.mkShell {
        name = "atlas-dev";

        nativeBuildInputs = with pkgs; [
          rustToolchain
          wasmBindgenCli
          cargo-tauri
          cargo-nextest # parallel runner of the Rust tests; doc tests stay with `cargo test --doc`
          pkg-config
          wrapGAppsHook3
          nodejs_26
          pnpm
          python
          # Virtual display and window inspection for native GUI tests.
          xvfb-run
          xvfb
          xauth
          xprop
          xwininfo
          xwd
          imagemagick
          xdotool
          dbus # dbus-run-session for the native GUI test
          git
          shellcheck # lint of the gate scripts (stage 06)
          curl
          # Local model server for the tutor's Ollama adapter live check (D-35, stage 05).
          # CPU build; one 4-8B model is pulled into ~/.ollama by hand (docs/tutor.md).
          ollama
        ];

        buildInputs = tauriLibs;

        PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers}";
        PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "true";
        # TLS for WebKitGTK/libsoup network stack.
        GIO_MODULE_DIR = "${pkgs.glib-networking}/lib/gio/modules";
        # Used by automation/build-wasm.sh to verify the CLI/crate version match.
        ATLAS_WASM_BINDGEN_CLI_VERSION = wasmBindgenCli.version;

        shellHook = ''
          # A host-level LD_LIBRARY_PATH (for example an alsa-lib built against a newer
          # glibc) breaks WebKitGTK and browsers started from Nix. Never inherit it.
          unset LD_LIBRARY_PATH
          # GSettings schemas for GTK file dialogs and correct scaling on Wayland.
          export XDG_DATA_DIRS="$GSETTINGS_SCHEMAS_PATH''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
        '';
      };
    in
    {
      devShells.${system}.default = devShell;

      # `nix flake check` builds the dev shell closure, proving every tool resolves.
      checks.${system}.devShell = devShell;

      formatter.${system} = pkgs.nixfmt;
    };
}
