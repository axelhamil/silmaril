{
  description = "Real-time upscaling, sharpening and DLSS 5 neural rendering for the videos on your screen";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "x86_64-linux"
        "aarch64-darwin"
      ];
      forEachSystem = build: lib.genAttrs systems (system: build nixpkgs.legacyPackages.${system});
    in
    {
      overlays.default = final: _previous: {
        silmaril = final.callPackage ./packaging/nix/package.nix { };
      };

      packages = forEachSystem (pkgs: rec {
        silmaril = pkgs.callPackage ./packaging/nix/package.nix { };
        default = silmaril;
      });

      apps = forEachSystem (pkgs: rec {
        silmaril = {
          type = "app";
          program = lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.silmaril;
          meta.description = "Enhance the video playing in a window";
        };
        default = silmaril;
      });

      devShells = forEachSystem (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.silmaril ];
          packages = [
            pkgs.cargo-deny
            pkgs.clippy
            pkgs.rust-analyzer
            pkgs.rustfmt
          ];
          env = lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
            LD_LIBRARY_PATH = lib.makeLibraryPath [
              pkgs.libGL
              pkgs.libx11
              pkgs.libxcb
              pkgs.libxcursor
              pkgs.libxi
              pkgs.libxkbcommon
              pkgs.pipewire
              pkgs.vulkan-loader
              pkgs.wayland
            ];
          };
        };
      });

      checks = forEachSystem (pkgs: {
        inherit (self.packages.${pkgs.stdenv.hostPlatform.system}) silmaril;
      });

      formatter = forEachSystem (pkgs: pkgs.nixfmt);
    };
}
