{
  inputs = {
    flake-parts.url = "github:hercules-ci/flake-parts";
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-flake.url = "github:juspay/rust-flake";
  };

  outputs =
    inputs@{ flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } (
      { self, ... }:
      {
        imports = [
          inputs.rust-flake.flakeModules.default
          inputs.rust-flake.flakeModules.nixpkgs
        ];
        systems = [
          "x86_64-linux"
        ];

        perSystem =
          {
            self',
            config,
            lib,
            pkgs,
            ...
          }:
          {
            rust-project.src =
              let
                unfilteredRoot = ./.; # The original, unfiltered source
              in
              lib.fileset.toSource {
                root = unfilteredRoot;
                fileset = lib.fileset.unions [
                  (config.rust-project.crane-lib.fileset.commonCargoSources unfilteredRoot)
                  # Handlebars templates compiled in via include_str!.
                  (lib.fileset.fileFilter (f: f.hasExt "in") unfilteredRoot)
                ];
              };

            # gpu-probe links against ocl-icd's libOpenCL at build time and
            # dlopens libvulkan/libEGL at runtime. addDriverRunpath puts
            # /run/opengl-driver/lib at the FRONT of the binary's RUNPATH so
            # the farm's symlinks win over the nixpkgs build-time paths.
            rust-project.crates.gpu-probe.crane.args = {
              buildInputs = [
                pkgs.ocl-icd
              ];
              nativeBuildInputs = [
                pkgs.addDriverRunpath
              ];
              postFixup = ''
                for f in $out/bin/*; do
                  addDriverRunpath "$f"
                done
              '';
            };

            devShells.default = pkgs.mkShell {
              inputsFrom = [
                self'.devShells.rust
              ];
              packages = [
                pkgs.nix
                pkgs.ocl-icd
                pkgs.pkg-config
              ];
            };

            packages.default = self'.packages.nix-opengl-driver;

            apps.gpu-probe = {
              type = "app";
              program = "${self'.packages.gpu-probe}/bin/gpu-probe";
            };
          };
      }
    );
}
