{
  description = "Terminal roguelike (Caves of Qud-inspired) dev environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    flake-utils.url = "github:numtide/flake-utils";
    crane.url = "github:ipetkov/crane";
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      flake-utils,
      crane,
    }:
    flake-utils.lib.eachSystem [ "x86_64-linux" "aarch64-darwin" ] (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
        inherit (pkgs) lib;
        rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        craneLib = (crane.mkLib pkgs).overrideToolchain rustToolchain;

        # Cargo sources plus data/ (read by blueprint tests at runtime),
        # gui/assets (fonts compiled in with include_bytes!) and
        # clippy.toml files (the determinism lints in game/ rely on them).
        src = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [
            (craneLib.fileset.commonCargoSources ./.)
            ./data
            # The frozen content front and gui tests run on.
            ./fixtures
            ./gui/assets
            # Bench builds and scenarios, read by its tests.
            ./bench
            (lib.fileset.fileFilter (file: file.name == "clippy.toml") ./.)
          ];
        };

        commonArgs = {
          inherit src;
          pname = "roguelike";
          version = "0.1.0";
          strictDeps = true;
        };

        # Dependencies built once and shared by every check.
        cargoArtifacts = craneLib.buildDepsOnly commonArgs;
      in
      {
        checks = {
          clippy = craneLib.cargoClippy (
            commonArgs
            // {
              inherit cargoArtifacts;
              # Nothing consumes a check's own target/ archive; skip storing it.
              doInstallCargoArtifacts = false;
              cargoClippyExtraArgs = "--workspace --all-targets -- -D warnings";
            }
          );

          test = craneLib.cargoTest (
            commonArgs
            // {
              inherit cargoArtifacts;
              # Nothing consumes a check's own target/ archive; skip storing it.
              doInstallCargoArtifacts = false;
              cargoTestExtraArgs = "--workspace";
            }
          );
        };

        devShells.default = pkgs.mkShell {
          packages = [
            rustToolchain
            pkgs.pi-coding-agent # .pi/extensions: types for `tsc` (shellHook)
            pkgs.typescript # .pi: `tsc --noEmit -p .pi`
            pkgs.jq # .claude/hooks/block-bash-file-reads.sh
            pkgs.fd # scripts/map.sh
            pkgs.ripgrep # scripts/connections.sh
            pkgs.ffmpeg # scripts/capture.sh
            pkgs.ast-grep # scripts/item.sh
            pkgs.kache # RUSTC_WRAPPER below
            pkgs.cargo-modules # scripts/modgraph.sh
            pkgs.graphviz # scripts/modgraph.sh (sccmap)
          ];
          # Every tsk worktree starts with an empty target/; kache shares compiled
          # crates between them (hardlinked from one content-addressed store), so
          # a slice no longer rebuilds the dependency tree. KACHE_DISABLED=1 builds
          # without kache.
          RUSTC_WRAPPER = "kache";
          # Our own crates skip the cache and always compile incrementally. By
          # default kache strips incremental from a crate's first build, so the
          # first edit after it recompiles the whole crate (25-40 s, not 5 s), and
          # again whenever it drops that state (docs/plans/game-split.md, Findings).
          # The price: a new worktree compiles our crates once instead of
          # restoring them.
          KACHE_PRESERVE_INCREMENTAL = "1";
          # The Nix-installed pi is the types' source (its package root *is*
          # @earendil-works/pi-coding-agent), so a nixpkgs bump moves them.
          shellHook = ''
            if root=$(git rev-parse --show-toplevel 2>/dev/null) && [ -d "$root/.pi" ]; then
              piRoot=${pkgs.pi-coding-agent}/lib/node_modules/pi-monorepo
              mkdir -p "$root/.pi/node_modules/@earendil-works" "$root/.pi/node_modules/@types"
              ln -sfn "$piRoot" "$root/.pi/node_modules/@earendil-works/pi-coding-agent"
              ln -sfn "$piRoot/node_modules/@types/node" "$root/.pi/node_modules/@types/node"
              ln -sfn "$piRoot/node_modules/@earendil-works/pi-ai" "$root/.pi/node_modules/@earendil-works/pi-ai"
              ln -sfn "$piRoot/node_modules/@earendil-works/pi-tui" "$root/.pi/node_modules/@earendil-works/pi-tui"
              ln -sfn "$piRoot/node_modules/typebox" "$root/.pi/node_modules/typebox"
            fi
          '';
        };
      }
    );
}
