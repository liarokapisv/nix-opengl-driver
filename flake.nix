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

            # nix-opengl-driver shells out to patchelf in --host-nvidia mode
            # (rewrites RUNPATH on copies of host-installed NVIDIA libs so
            # transitive NVIDIA→NVIDIA deps resolve within the farm). Wrap
            # the binary so patchelf is on PATH regardless of the user's
            # shell. `nix` is NOT wrapped in — the user's chosen nix is the
            # right one for Mesa / NVIDIA-build-time builds.
            rust-project.crates.nix-opengl-driver.crane = {
              args.nativeBuildInputs = [ pkgs.makeWrapper ];
              # `extraBuildArgs` is layered on top of `args` only for the
              # final binary derivation, not for the cargo-deps prebuild
              # (which has no `$out/bin/nix-opengl-driver` to wrap).
              extraBuildArgs.postFixup = ''
                wrapProgram $out/bin/nix-opengl-driver \
                  --prefix PATH : ${pkgs.patchelf}/bin
              '';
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
                pkgs.patchelf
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
