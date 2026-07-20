{
  description = "Rust + ECL embedding experiment";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.05";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustup
            pkg-config
            ecl
            clang
            libclang
          ];

          LIBCLANG_PATH = "${pkgs.libclang.lib}/lib";
          ECL_HOME = "${pkgs.ecl}";
        };
      });
}
