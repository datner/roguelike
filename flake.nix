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
            pkgs.jq # .claude/hooks/block-bash-file-reads.sh
            pkgs.fd # scripts/map.sh
            pkgs.ripgrep # scripts/connections.sh
            pkgs.ffmpeg # scripts/capture.sh
            pkgs.ast-grep # scripts/item.sh
            pkgs.sccache # scripts/fan.sh: one compiler cache across fan worktrees
          ];
        };
      }
    );
}
