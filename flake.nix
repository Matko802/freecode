{
  description = "FreeCode: a LarpCode fork with Tor-only egress";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: rec {
        freecode = pkgs.callPackage ./freecode.nix { };
        default = freecode;
      });

      overlays.default = final: _prev: {
        freecode = final.callPackage ./freecode.nix { };
      };
    };
}
