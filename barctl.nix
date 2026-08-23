{ pkgs, ... }: {
  home.packages = [
    (pkgs.rustPlatform.buildRustPackage {
      pname = "barctl";
      version = "0.1.0";
      src = ./barctl;
      cargoLock.lockFile = ./barctl/Cargo.lock;
    })
  ];
}
